# The kinds that kinegraph carries

The kinds that shape a graph and that start a run. An author's own kinds are effects and processes, each stated by its manifest. These twelve are kinegraph's own: the check and the machine carry them, a document names them with no namespace, and each is at version `1`. This page builds on the [foundations](foundations.md), on [types](types.md), on [the document](document.md) and on [the manifest](manifest.md), and uses their words. It says, for each kind, what `with` takes, which ports the node has and what each emits, and what the node does.

## 1. The twelve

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
| `approval` | an approval | stays open |
| `on_start`, `on_call` | a trigger | settles once |

In the tables below, "takes" says what form of value a node may write in a field, as a manifest's `x-takes` does (manifest §2): a literal alone, an expression, or a template. None of these kinds does its work in attempts, so none takes `retry` or `timeout_seconds` (document §7).

## 2. A value and a choice

### transform

| Field | What it holds | Takes | |
|---|---|---|---|
| `value` | what to work out | an expression | required |
| `value_schema` | a schema that states the value's type, where the check cannot work it out (types §2.4) | a literal | |

`main` emits an object with one key, `value`. Where the expression gives no value, `value` is null (types §2.6). An expression that fails when it runs fails the firing. Where `value_schema` is stated, the engine validates the value against it (types §2.5).

### switch

| Field | What it holds | Takes | |
|---|---|---|---|
| `cases` | a list of at least one case. A case is an object with `port`, a port's name, and `when`, a guard | a literal, and each `when` a guard | required |
| `default_port` | the port that is made active where no case's guard holds | a literal | |
| `mode` | `first_match`, which it is where left out, or `all_matches` | a literal | |

A switch has a port for each case and one for `default_port`. Under `first_match` the first case in the list whose guard holds makes its port active, and under `all_matches` every case whose guard holds does. Where none holds, the default port is active. Where none holds and no default is stated, no port is active: the firing has succeeded, and every edge that leaves the switch is not taken.

Each active port emits an object with one key, `active_ports`: the names of the ports made active in that firing.

No two cases name one port, though `default_port` may name a case's port. Every port of a switch has an edge that leaves it: the check refuses a switch with a port that leads nowhere. A guard that cannot be evaluated fails the switch (foundations §2.2).

### if_else

| Field | What it holds | Takes | |
|---|---|---|---|
| `when` | a guard | a guard | required |

An `if_else` has two ports, `true` and `false`, and makes one of them active by its guard. The active port emits an object with two keys: `active_ports`, as a switch's, and `result`, the guard's answer. A port of an `if_else` may be left with no edge.

## 3. A map and its collect

### map

| Field | What it holds | Takes | |
|---|---|---|---|
| `over` | the list | an expression | required |
| `max_items` | the map's cap: the most items that it takes. It is at least 1, and 500 where left out (foundations §2.6) | a literal | |
| `max_concurrent` | how many items' work goes on at one time. It is at least 1, and where left out there is no limit | a literal | |

A map has one port, `each`, which emits one token for each item: an object with `value`, the item, and `index`, its position in the list from 0. Each token has a tag of its own, and opens the map's region (foundations §2.1).

A map takes the first `max_items` items of its list and leaves the rest out. With `max_concurrent`, the work of that many items goes on at once, in the order of the list, and the others wait their turn. A list with no item makes no token, and the map's collect then fires at once with nothing gathered. A value that is not a list fails the firing before any item is taken (types §2.5).

### collect

| Field | What it holds | Takes | |
|---|---|---|---|
| `tolerated_failures` | how many failed items the collect tolerates: `{"count": n}`, a number of items, or `{"fraction": f}`, a part of the items taken, from 0 to 1. Left out, it tolerates every failure | a literal | |
| `straggler_timeout_seconds` | how long the collect waits for the items' work, from when the map emitted. It is at least 1, and where left out the collect waits for all of it | a literal | |

A collect has one port, `main`, which emits an object:

| Key | What it holds |
|---|---|
| `results` | for each item whose work succeeded, in the order of the list: what the node before the collect emitted for it |
| `failures` | for each item whose work failed: its `index`, and its `error` |
| `count`, `failure_count`, `cancelled_count` | how many items succeeded, failed, and were cancelled |
| `statuses` | for each item, in the order of the list: `completed`, `failed` or `cancelled` |

The node before the collect is the one that its in-edge leaves. Where a collect has several in-edges, it reads for each item the first of them, in the order of the document's edges, whose node fired for that item.

A collect fires when the work of every item has settled, or when its `straggler_timeout_seconds` have passed. Then each item still at work is cancelled, and counts as neither a success nor a failure. Under `{"count": n}` the collect fails once more than n items have failed, and under `{"fraction": f}` once more than f of the items taken have, the product rounded down. It fails as soon as that is so, without waiting for the rest, and the items still at work are cancelled.

What a collect emits is at most 1,048,576 bytes as JSON, and a collect that gathered more fails. Where its map failed or was skipped, the collect is skipped.

## 4. A timer

### wait

| Field | What it holds | Takes | |
|---|---|---|---|
| `duration_seconds` | how long to wait, in whole seconds, from 1 to 2,592,000, which is 30 days | an expression | one of the two |
| `until` | the instant to wait for, at most 30 days ahead | an expression | |

A node states exactly one of the two. `main` emits an object with `resumed_at`, the instant at which the wait ended, and `waited_seconds`, the length of the wait that was set.

The check refuses a literal that is out of range. A value that is worked out in a run and is out of range fails the firing. An `until` that has passed ends the wait at once.

## 5. Between a workflow and its caller

### emit

| Field | What it holds | Takes | |
|---|---|---|---|
| `name` | the emission's name, written as a node's id is | a literal | required |
| `payload` | what is emitted, an object. Left out, it is an empty object | an expression | |
| `data_schema` | the schema of the payload | a literal | |
| `cap` | the most emissions under this name that a caller takes from one called run. It is 500 where left out | a literal | |

An emit hands its payload to the run's caller: the call node that started the run emits it, on its port of that name. So a workflow's emits are part of its interface (types §2.7).

`main` emits an object with `name`, `payload` and `delivered`. `delivered` is false where the run has no caller, where no edge leaves that port of the call node, where that port is at its cap, and where the handing over failed. The emit has succeeded all the same: a workflow runs alike whether it was called or started.

Where `data_schema` is stated, the engine validates the payload against it, and a payload that does not pass fails the firing (types §2.5). No two emits of a document share a name, with the case of letters ignored, and none is named `completed` or `failed`, which are a call's own ports.

### receive

| Field | What it holds | Takes | |
|---|---|---|---|
| `name` | the receive's name, written as a node's id is | a literal | required |
| `data_schema` | the schema of a message's payload | a literal | |
| `cap` | the most messages that the receive admits. It is 500 where left out, and 1 for a receive that takes one message | a literal | |

A receive has one port, `main`. Each message that it admits is a token there, with the message's payload as it came and a tag of its own (foundations §2.5). A receive has no in-edge and no firing, so it takes no `join`, `when` or `on_error` (document §7).

No two receives of a document share a name, with the case of letters ignored.

### call

| Field | What it holds | Takes | |
|---|---|---|---|
| `workflow` | the name of the workflow to run, in the caller's own space | a literal | required |
| `arguments` | what the called run is started with | an expression | |

A call states no ports. It has two that close, and one for each emission of the workflow that it calls:

| Port | What it emits |
|---|---|
| `completed` | the called run's output, where that run ended as `completed` |
| `failed` | an error, where the call could not start a run or the run ended in another way |
| one for each emit of the called workflow, under the emit's name | that emit's payload, up to the emit's `cap` |

A call chooses its callee when it fires: the live revision of the workflow of that name. The called run starts from the callee's `on_call` trigger, with `arguments` as its event. A document alone does not know its callee, so a deployment checks the two together: that `arguments` fits the callee's input, and that each port which an edge or a message edge of the caller names is one that the callee gives (types §2.7).

A call closes on `failed` where no workflow of that name is live, where the callee has no `on_call` trigger, where `arguments` does not pass the callee's input schema, where the call would nest deeper than 5 (foundations §2.6), and where the called run ended as `failed` or `cancelled`. The error's `type` says which.

When the caller's run ends, the called run is asked to stop.

## 6. A person's answer

### approval

| Field | What it holds | Takes | |
|---|---|---|---|
| `title` | what is asked, in a line | a template | required |
| `context` | what a person needs to know to answer | a template | |
| `window_seconds` | how long the approval waits for an answer, from 60 to 2,592,000. It is 259,200, three days, where left out | a literal | |

An approval has three ports, and each closes:

| Port | What it emits |
|---|---|
| `approved`, `rejected` | an object with `resolved_by`, who answered; `comment`, their words or null; and `resolved_at`, an instant |
| `timed_out` | an object with `expired_at`, an instant |

The first answer counts. Where none comes within the window, the approval closes on `timed_out`. Where the run ends first, the approval is withdrawn, and no answer to it is taken.

## 7. Triggers

Every trigger takes `event_schema` and `input_mapping`, and emits its event on `main` (document §5). These two take nothing more.

- **`on_start`** takes a start of the workflow by its name. Its event is what the start gives, and an empty object where the start gives nothing.
- **`on_call`** takes a call from another workflow. Its event is the call's `arguments`. A document has at most one.

## 8. What the check refuses

Beside what the document page refuses of every node (document §7), the check refuses:

1. a field under `with` that the kind does not take, or a value that does not pass the kind's schema for it;
2. a switch with no case, with two cases that name one port, or with a port that no edge leaves;
3. a `max_items`, a `max_concurrent`, a `straggler_timeout_seconds` or a `cap` below 1, and a `tolerated_failures` that is neither a count of 0 or more nor a fraction from 0 to 1;
4. a wait that states both of its fields or neither, or a literal one that is out of range;
5. two emits, or two receives, that share a name, and an emit named `completed` or `failed`;
6. an `approval` whose `window_seconds` is out of range;
7. a second `on_call` trigger.

The foundations add what the check refuses of a map and of a collect in the graph (§2.1).

## 9. Words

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

**Why an approval's wait is `window_seconds`.** `timeout_seconds` is how long one attempt may take (document §2), and an approval makes no attempt. One name for two lengths of time would have each read as the other.

**Why the names of emits and of receives ignore case.** A caller names an emit as a port and a sender names a receive in a message edge. Two that differed only in the case of a letter would be told apart by the engine and confused by everyone who wrote them.
