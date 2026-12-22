# The kinds that kinegraph carries

The kinds that shape a graph and that start a run. An author's own kinds are effects and processes, each stated by its manifest. These thirteen are kinegraph's own, with a fourteenth, `on_webhook`, that the [starts](starts.md) page states: the check and the machine carry them, a document names them with no namespace, and each is at version `1`. Three kinds more have no namespace, effects whose work a worker does, and the [pack](pack.md) page states them. A fourth, `agent`, is a process whose turns a worker takes, and the [agent](agent.md) page states it. This page builds on the [foundations](foundations.md), on [types](types.md), on [the document](document.md) and on [the manifest](manifest.md), and uses their words. It says, for each kind, what `with` takes, which ports the node has and what each emits, and what the node does.

## 1. The thirteen

| Kind | What a node of it is | Its work |
|---|---|---|
| `transform` | a value worked out from what came before | settles once |
| `switch`, `if_else` | a choice | settles once |
| `map` | a map | settles once |
| `collect` | a collect | settles once |
| `wait` | a timer | settles once |
| `emit` | an emission to the run's caller | settles once |
| `receive` | a receive | has no firing |
| `call` | a call | stays open |
| `approval` | an approval node | stays open |
| `on_start`, `on_call` | a trigger | settles once |
| `placeholder` | a node whose kind is not written yet | settles once, in attempts |

In the tables below, "takes" says what form of value a node may write in a field, as a manifest's `x-takes` does (manifest §2): a literal alone, an expression, a template, or a secret alone. None of these kinds but `placeholder` does its work in attempts, so none but it takes `retry` or `timeout_seconds` (document §7).

The sections below give each kind the ports that it emits on. A node of every kind that settles once has one port more, `error`, on which nothing is emitted (foundations §2.3).

## 2. A value and a choice

### transform

| Field | What it holds | Takes | |
|---|---|---|---|
| `value` | what to work out | an expression | required |
| `value_schema` | a schema that states the value's type, where the check cannot work it out (types §2.4) | a literal | |

`main` emits an exact object with one key, `value`. Where the expression gives no value, the key is left out (types §2.6), and the check knows a read of it as one that may be missing. An expression that fails when it runs fails the firing, with `expression.failed` ([errors](errors.md) §3.1). Where `value_schema` is stated, the engine validates the value against it (types §2.5), and an expression that gives no value does not pass. `value` then has the type that `value_schema` states, whatever type the check works out for the expression: the check does not hold the one to the other, and the validation is what holds. Where `value_schema` is left out, `value` has the type that the check works out (types §2.4).

### switch

| Field | What it holds | Takes | |
|---|---|---|---|
| `cases` | a list of at least one case. A case is an object with `port`, a port's name, and `when`, a guard | a literal, and each `when` a guard | required |
| `default_port` | the port that is made active where no case's guard holds | a literal | |
| `mode` | `first_match`, which it is where left out, or `all_matches` | a literal | |

A switch has a port for each case and one for `default_port`. Under `first_match` the first case in the list whose guard holds makes its port active, and under `all_matches` every case whose guard holds does. Where none holds, the default port is active. Where none holds and no default is stated, no port is active: the firing has succeeded, and every edge that leaves the switch is not taken.

Each active port emits an exact object with one key, `active_ports`, which is always there: a list of text, the names of the ports made active in that firing.

No two cases name one port, though `default_port` may name a case's port. Neither a case nor `default_port` names the port `error`, which a node that settles once has (foundations §2.3). Every port that a case or `default_port` names has an edge that leaves it: the check refuses a switch with such a port that leads nowhere. A guard that cannot be evaluated fails the switch (foundations §2.2).

### if_else

| Field | What it holds | Takes | |
|---|---|---|---|
| `when` | a guard | a guard | required |

An `if_else` has two ports, `true` and `false`, and makes one of them active by its guard. The node's own `when`, where it has one, is read first, as on any node (foundations §2.2); `with.when` then chooses the port. The active port emits an exact object with two keys, each always there: `active_ports`, as a switch's, and `result`, a boolean, the guard's answer. A port of an `if_else` may be left with no edge.

## 3. A map and its collect

### map

| Field | What it holds | Takes | |
|---|---|---|---|
| `over` | the list | an expression | required |
| `max_items` | the map's cap: the most items that it takes. It is at least 1, and 500 where left out (foundations §2.6) | a literal | |
| `max_concurrent` | how many items' work goes on at one time. It is at least 1, and where left out there is no limit | a literal | |

A map has one port, `each`, which emits one token for each item: an object with `value`, the item, and `index`, its position in the list from 0. Each token has a tag of its own, and opens the map's region (foundations §2.1).

A map takes the first `max_items` items of its list and leaves the rest out. With `max_concurrent`, the work of that many items goes on at once, in the order of the list, and the others wait their turn. A list with no item makes no token, and the map's collect then fires at once with nothing gathered. A value that is not a list fails the firing before any item is taken, with `config.violated` (types §2.5).

### collect

| Field | What it holds | Takes | |
|---|---|---|---|
| `tolerated_failures` | how many failed items the collect tolerates, as an object with one of two keys: `{"count": n}`, a number of items, or `{"fraction": f}`, a part of the items taken, from 0 to 1. Left out, it tolerates every failure | a literal | |
| `straggler_timeout_seconds` | how long the collect waits for the items' work, from when the map emitted. It is at least 1, and where left out the collect waits for all of it | a literal | |

A collect has one port, `main`, which emits an object:

| Key | What it holds |
|---|---|
| `results` | for each item whose work succeeded, in the order of the list: what the node before the collect emitted for it |
| `failures` | for each item whose work failed: its `index`, and its `error` ([errors](errors.md) §3.2) |
| `count`, `failure_count`, `cancelled_count` | how many items succeeded, failed, and were cancelled |
| `statuses` | for each item, in the order of the list: `completed`, `failed` or `cancelled` |

The node before the collect is the one that its in-edge leaves. Where a collect has several in-edges, it reads for each item the first of them, in the order of the document's edges, whose node fired for that item. `results` is a list of what that node emits. Where the in-edges leave nodes that emit different types, its items are `unknown`.

An item's work *succeeded* where that node's firing succeeded and did not close on `failed`. It *failed* where the firing failed, is `upstream_failed` or closed on `failed`, and where no node before the collect fired for the item at all. It was *cancelled* where it had not settled when the collect fired. So an item that a guard skipped counts as a failed one: a list is narrowed in the map's `over`, before its items are taken.

A collect fires when the work of every item has settled, or when its `straggler_timeout_seconds` have passed. Then each item still at work is cancelled. A cancelled item counts as neither a success nor a failure. Under `{"count": n}` the collect fails once more than n items have failed, and under `{"fraction": f}` once more than f of the items taken have, the product rounded down. It fails as soon as that is so, with `collect.tolerance_exceeded`, without waiting for the rest, and the items still at work are cancelled.

What a collect emits is a value, and a collect that gathered more than a value may hold fails, with `emission.violated` ([bounds](bounds.md) §1). Where its map failed or was skipped, the collect is skipped. Neither a join nor a guard of its own decides when a collect fires, so it takes no `join` and no `when` (document §7).

## 4. A timer

### wait

| Field | What it holds | Takes | |
|---|---|---|---|
| `duration_seconds` | how long to wait, in whole seconds, from 1 to 2,592,000, which is 30 days | an expression | one of the two |
| `until` | the instant to wait for, at most 30 days ahead | an expression | |

A node states exactly one of the two. The step that fires the node sets the wait's timer (machine §5.2): to that step's `now` and `duration_seconds` more, or to `until` where `until` is after that `now` (below). `main` emits an exact object with two members, each always there:

- `resumed_at`, an instant (types §2.6), at which the wait ended: the `now` of the step that takes the timer's `timer_fired` (machine §5.5).
- `waited_seconds`, a number, the length of the wait that was set: the instant that the timer was set to, less the `now` of the step that set it, in seconds. With `duration_seconds` it is the value of `duration_seconds`. With `until` it has a fraction where the two instants are not a whole number of seconds apart. It is the length that was asked for and not the time that passed, so a timer that fires late gives the same.

The check refuses a literal that is out of range. A value that is worked out in a run and is out of range fails the firing, with `config.violated`. An `until` that has passed ends the wait at once: where it is not after the `now` of the step that fires the node, that step sets no timer and settles the firing itself, with its `now` as `resumed_at` and 0 as `waited_seconds`.

## 5. Between a workflow and its caller

### emit

| Field | What it holds | Takes | |
|---|---|---|---|
| `name` | the emission's name, written as a node's id is | a literal | required |
| `payload` | what is emitted, an object. Left out, it is an empty object | an expression | |
| `data_schema` | the schema of the payload | a literal | |
| `cap` | the most emissions under this name that a caller takes from one called run. It is 500 where left out | a literal | |

An emit hands its payload to the run's caller: the call node that started the run emits it, on its port of that name. So a workflow's emits are part of its interface (types §2.7).

`main` emits an object with `name`, `payload` and `delivered`. `delivered` is false where the run has no caller, where the call node has no port of that name, and where the caller has said that the port is at its cap ([machine](machine.md) §5.7). It says what the run knew as the emit fired. The emit has succeeded all the same: a workflow runs alike whether it was called or started.

Where `data_schema` is stated, the engine validates the payload against it, and a payload that does not pass fails the firing, with `emission.violated` (types §2.5). No two emits of a document share a name, with the case of letters ignored, and none is named `completed` or `failed`, which are a call's own ports.

### receive

| Field | What it holds | Takes | |
|---|---|---|---|
| `name` | the receive's name, written as a node's id is | a literal | required |
| `data_schema` | the schema of a message's payload | a literal | |
| `cap` | the most messages that the receive admits. It is 500 where left out. A receive that takes one message states 1 | a literal | |

A receive has one port, `main`. Each message that it admits is a token there, with the message's payload as it came and a tag of its own (foundations §2.5). A receive has no in-edge and no firing, so it takes no `join`, `when` or `on_error` (document §7).

No two receives of a document share a name, with the case of letters ignored.

### call

| Field | What it holds | Takes | |
|---|---|---|---|
| `workflow` | the name of the workflow to run, in the caller's own space | a literal | required |
| `arguments` | what the called run is started with | an expression | |

A call states no ports. It has two that close, and one for each emit of its callee that an edge or a message edge of the caller's document leaves:

| Port | What it emits |
|---|---|
| `completed` | the called run's output, where that run ended as `completed` |
| `failed` | an error, where the call could not start a run or the run ended in another way |
| one for an emit of the callee, under the emit's name | that emit's payload, up to the emit's `cap` |

A call chooses its callee when it fires: the live revision of the workflow of that name. The called run starts from the callee's `on_call` trigger, and `arguments` is its input (§7). A document alone does not know its callee, so a deployment checks the two together: that `arguments` fits the callee's input, and that each port of the call is an emit of the callee (types §2.7). A deployment checks the workflows of a space together, so a change to a callee is checked against each of its callers too. Inside a region, a deployment refuses a call with a port for an emit whose `cap` is above 1 (foundations §2.1).

A call closes on `failed` in five cases, and the error's `type` says which:

| `type` | The call closes on `failed` where | `details` holds |
|---|---|---|
| `call.not_live` | no workflow of that name is live | |
| `call.not_callable` | the callee has no `on_call` trigger | |
| `call.arguments_violated` | `arguments` does not pass the callee's input schema | the violation (types §2.5) |
| `call.too_deep` | the call would nest deeper than 5 (foundations §2.6) | |
| `call.not_completed` | the called run ended in any way other than `completed` | `status`, how that run ended, and `error`, its own, where it has one |

An `arguments` that cannot be worked out is none of these: it fails the firing, as a configuration that cannot be resolved does on any node (machine §5.2).

When the caller's run ends, the called run is asked to stop.

## 6. A person's answer

### approval

| Field | What it holds | Takes | |
|---|---|---|---|
| `title` | what is asked, a text of at least one character | a template | required |
| `context` | what a person needs to know to answer | a template | |
| `window_seconds` | how long the approval waits for an answer, from 60 to 2,592,000. It is 259,200, three days, where left out | a literal | |

An approval node has three ports, and each closes:

| Port | What it emits |
|---|---|
| `approved`, `rejected` | an object with `resolved_by`, who answered; `comment`, their words or null; and `resolved_at`, an instant |
| `timed_out` | an object with `expired_at`, an instant |

An approval node asks no work of anything outside the engine, so nothing of it can fail, and it has no `failed` port. The first answer that counts closes it, on `approved` or `rejected` (machine §5.6). Where none comes within the window, the node closes on `timed_out`. Where the run ends first, the approval is withdrawn, and no answer to it is taken.

## 7. Triggers

A trigger emits its event on `main` (document §5).

- **`on_start`** takes a start of the workflow by its name. Its event is what the start gives, and an empty object where the start gives nothing. It takes `event_schema` and `input_mapping`, and nothing more.
- **`on_webhook`** takes a request from outside. The [starts](starts.md) page states it, with the door at which such a request arrives (§4).
- **`on_call`** takes a call from another workflow. Its event is the call's `arguments`, and they are the run's input as they stand: `input_schema` is their schema, the event that the trigger emits has that type, and an `on_call` takes neither `event_schema` nor `input_mapping`. A document has at most one.
- **A provider's event** is a trigger of a kind that is the provider's own, which has a manifest ([providers](providers.md) §2).

## 8. A kind that is not written yet

### placeholder

| Field | What it holds | Takes | |
|---|---|---|---|
| `input_schema` | the schema of the object that the kind is to take | a literal | required |
| `output_schema` | the schema of what the kind is to give | a literal | required |
| `example_output` | a value that the kind could give | a literal | required |
| `arguments` | what a node of the kind would be given. Left out, it is an empty object, which the check holds to `input_schema` as it holds what is written | an expression | |

A placeholder stands where a kind is still to be written, and holds what that kind is to take and give. The node's `description` says what the kind is to do (document §2). `input_schema` and `output_schema` each hold a schema, which the check reads, and refuses where it is not one.

A placeholder's shape is `effect` (manifest §1). It has an effect's two ports (manifest §3), `main`, whose type is `output_schema`, and `error`, and it takes `retry` and `timeout_seconds` as an effect does. The check holds `arguments` to `input_schema` as it holds a node's configuration to its kind's `config` (types §2.3), and it types each read of `main` by `output_schema`. So the graph around the node is checked before its kind exists. When the kind is written the node names it, what stood under `arguments` stands under `with`, and the rest of the node stays as it is.

Nothing does a placeholder's work. A rehearsal answers for its attempts as it answers for any effect's, and `example_output` is its example (manifest §4). A deployment of a document that holds a placeholder is refused ([deployments](deployments.md) §3), so no run meets one.

## 9. What the check refuses

Beside what the document page refuses of every node (document §7), the check refuses:

1. a field under `with` that the kind does not take, or a value that does not pass the kind's schema for it;
2. a switch with no case, with two cases that name one port, with a case or a `default_port` that names the port `error`, or with a port of theirs that no edge leaves;
3. a `max_items`, a `max_concurrent`, a `straggler_timeout_seconds` or a `cap` below 1, and a `tolerated_failures` that is not one of a count of 0 or more and a fraction from 0 to 1;
4. a wait that states both of its fields or neither, or a literal one that is out of range;
5. two emits, or two receives, that share a name, and an emit named `completed` or `failed`;
6. an `approval` whose `window_seconds` is out of range, or whose `title` is a literal with no character;
7. a second `on_call` trigger, or an `on_call` that states `event_schema` or `input_mapping`;
8. a placeholder whose `input_schema` or `output_schema` is not a schema, whose `input_schema` is not the schema of an object, or whose `example_output` does not pass `output_schema`;
9. `placeholder` as a kind that a node's configuration lists in the field that its kind's manifest marks with `node_kinds` (manifest §3): nothing does a placeholder's work.

The foundations add what the check refuses of a map and of a collect in the graph (§2.1).

## 10. Words

These add to the words of the four pages that this one builds on.

| Word | Meaning |
|---|---|
| **called run** | the run that a call node started |
| **window** | how long an approval waits for its answer |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| scatter, fan-out, fan-in | a map takes items; a collect gathers |
| subscribed port | a call's port for an emission of its callee |
| cardinality | a port emits once, or up to its cap |

## Why

**Why a switch's ports each need an edge, and an if's do not.** A case that leads nowhere is a branch that someone wrote and nothing follows, which is a mistake far more often than a wish. An `if_else` with one arm is the plain "do this where that holds", and asking for an empty second arm would add a node that does nothing.

**Why a collect tolerates every failure unless it says otherwise.** A list is most often gathered for what could be had from it: the answers of the vendors that did answer. A collect that failed at the first failed item would have every author write the tolerance. One that states a count or a fraction fails early, since nothing that the other items do can bring it back under.

**Why a collect is skipped where its map did not run.** With no list there is nothing to gather, and an empty result would read as a list that had no items. A map over a list with no item did run, and its collect fires with nothing gathered.

**Why a call states no ports.** Its ports are the callee's emits, and the callee states those. A list of them on the caller would be a second statement that the deployment had to hold to the first.

**Why an emit succeeds where nothing was delivered.** A workflow is written once and run both ways, called and started. An emit that failed with no caller would make every such workflow fail when started by its name.

**Why an approval's window is `window_seconds`.** `timeout_seconds` is how long one attempt may take (document §2), and an approval makes no attempt. One name for two lengths of time would have each read as the other.

**Why a placeholder is a node.** A graph is most often drawn before every kind in it is written. With the node in the graph, its edges, the reads of what it gives and everything after it are checked and rehearsed now, and what the kind has to take and give is written where the kind's author will read it. A note beside the document would be held to nothing.

**Why a placeholder has an effect's ports.** Most kinds that an author writes are effects. A node that already has `main` and `error` becomes the real one by naming its kind, and no edge or read around it changes.

**Why a deployment refuses a placeholder.** A live workflow with a node whose work nothing can do would fail at that node in every run. The refusal says so once, before any run starts.

**Why the names of emits and of receives ignore case.** A caller names an emit as a port and a sender names a receive in a message edge. Two that differed only in the case of a letter would be told apart by the engine and confused by everyone who wrote them.
