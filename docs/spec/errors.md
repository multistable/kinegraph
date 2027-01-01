# Errors

What an error is, which errors the engine makes, and what a kind states of its own.

Every way in which the work of a run fails has a name, its *error type*. The engine makes some errors itself, and §3 names every one of them. The others are a kind's own, and the kind's manifest states them (§4). So whatever reads a run's error, a node's rule for retries, a guard, a caller or a person, can know the whole of what it may be under a build before that build takes a step of any run. A run that a later build goes on with ([versions](versions.md) §2) may meet an error that the later build adds, and a client that does not know it takes it as §3 says.

## 1. An error, a failure and a violation

**An error** is an exact object ([types](types.md) §2.1) of two keys, `type` and `message`, and of a third, `details`, where its error type states any. The errors that a provider's worker gives of an upkeep are the one exception, and §3.4 states it.

| Key | What it holds |
|---|---|
| `type` | its error type (§2) |
| `message` | text for a person. Nothing decides by it |
| `details` | an object with the keys that the error type states (§3, §4). An error whose error type states none has no `details` |

**A failure** is the value that an attempt settles with where its work did not succeed ([worker](worker.md) §3). It is an error with two more keys:

| Key | What it holds |
|---|---|
| `retryable` | false where another attempt could not help |
| `retry_after_seconds` | how long to wait before another attempt, where what failed said so. It is left out otherwise |

**A violation** is the [types](types.md) page's, which says what one describes (types §2.5). This page states its form, an exact object of three keys:

| Key | What it holds |
|---|---|
| `at` | a JSON Pointer (RFC 6901) to the position in the value. It is empty where the whole value is meant, as for a bound. Of what a kind's types refuse, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault. `found` is said of that place |
| `expected` | what the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote |
| `found` | the kind of value that was found there, as text, or `missing` where a required key, or the whole value, is not there |

A violation never carries the value. It does not say where the value entered: what carries it says that. An error says it by its error type, and the error's `details` are then the violation. A refusal says it by its reason ([API](api.md) §4), and a message by its verdict ([foundations](foundations.md) §2.5).

## 2. An error type

**An error type is two or more parts joined by dots.** Each part is a lower-case letter and then lower-case letters, digits and `_`, the letters and digits being ASCII's ([foundations](foundations.md) §5): `attempt.lost`, `shop.busy`.

**A kind's own error type opens with the kind's namespace** ([document](document.md) §2), so a kind `shop.refund@1` states `shop.busy` and never `billing.busy`. A kind with no namespace is kinegraph's own, and the page that states the kind states its error types ([pack](pack.md), [agent](agent.md)).

**No kind states an error type of §3.** The engine, a library, a provider and a runner make those, each where its row says.

## 3. The errors that the engine makes

The four tables below name every error that the engine or a runner makes, and every one that a worker's library, the library of a mounted process or a provider makes of a firing.

A later build may add an error to these tables (API §9). A client that does not know an error type takes it as a name: it shows the error's message, and goes by a failure's `retryable` and `retry_after_seconds` (§1).

### 3.1 Of a firing

Each of these is the error of a firing that failed, or of one that closed on `failed`. A job that a process asked for ends with some of them too ([machine](machine.md) §5.11), and an attempt at an upkeep's job fails with some (§3.4). Where it settled an attempt, the last column says whether the rule for retries may ask for another (machine §5.3): whatever makes the error gives its failure that `retryable`. Where the column is empty, the error settles no attempt.

| `type` | Made where | `details` | Another attempt |
|---|---|---|---|
| `attempt.lost` | the engine had no beat for 90 seconds (worker §4) | | allowed |
| `attempt.timed_out` | the attempt had not ended by its deadline (worker §4) | | allowed |
| `attempt.no_worker` | no worker that carries its kind and version was handed the attempt in its `timeout_seconds` (worker §4); or, under the Temporal runner, a worker that does not carry them was handed it, and Temporal's library failed it ([Temporal runner](temporal.md) §5) | | allowed |
| `attempt.no_runner` | the kind is mounted under a runner that is not the server's ([manifest](manifest.md) §1) | | not allowed |
| `attempt.crashed` | the kind's code ended in an error that it did not give as a failure, and its library caught it | | allowed |
| `closing.missing` | the work of a mounted process ended while its firing was open (machine §5.3) | | not allowed |
| `result.violated` | a result did not pass a schema or a value's bound (worker §3, [bounds](bounds.md) §1), or a turn's result asked for what machine §5.11 does not let it | the violation, with `at` counted from the result | allowed |
| `failure.violated` | a failure did not pass. One that arrived for a firing's attempt or an asked job's (§4) was not in the form of a failure (§1), or named an error type that the kind does not state and that no library or provider makes, or held details that do not pass what is stated for its error type, or did not pass a value's bound (bounds §1). One that a provider's worker gave of an upkeep was not in the form that §3.4 gives. Or the signal by which the work of a mounted process ended held a key that it does not take ([Temporal runner](temporal.md) §6) | the violation, with `at` counted from the failure, or from that signal | as the failure said |
| `secret.not_found` | the library found no value of a secret that the configuration reads (worker §2) | `name`, the secret's, and `what`, which says what the library did not find: `folder`, where nothing names a folder of secrets, or what is named is no folder that the library can enter; `space`, where that folder holds no folder of the job's space that the library can enter; `file`, where the space's folder holds no file of the name that the library can read; or `text`, where the file is not UTF-8 | not allowed |
| `connection.not_found` | the provider knows no connection of the name that the node gives ([providers](providers.md) §3) | `name`, the connection's | not allowed |
| `config.violated` | the node's configuration does not pass its kind's schema or a value's bound, as the engine found with its reads resolved, when the firing started. Of a job that a process asked for, its configuration does not pass its kind's schema or a value's bound, or the turn's `with` gives a field that the node's item gives (machine §5.11), or a position that its kind's manifest says takes a secret alone ([manifest](manifest.md) §2) | the violation | |
| `given.violated` | the kind's own types refuse what the work is given, as the library found (worker §2): the configuration with its secrets in or, of a turn of a process, its `state` or its `event` | the violation, with `at` counted from `given` | allowed |
| `expression.failed` | an expression of the node failed as it ran (types §2.4), or a guard gave no boolean | `position`, a JSON Pointer into the document to the expression | |
| `emission.violated` | a value that the engine worked out for a port, or an emission that arrives as an occurrence of its own and closes a firing, does not pass what types §2.5 holds it to: the port's schema, a value's bound, and on `failed` the errors that the kind states (§4) | the violation | |
| `collect.tolerance_exceeded` | more items failed than the collect tolerates ([kinds](kinds.md) §3) | `failure_count` and `count`, as the collect emits them | |
| `call.not_live`, `call.not_callable`, `call.arguments_violated`, `call.too_deep`, `call.not_completed` | a call closed on `failed` (kinds §5, which says where each is made) | as kinds §5 says | |
| `run.ended` | the firing was still running when its run ended, by the machine or from outside it (foundations §2.3, [record](record.md) §3) | `status`, the run's | |

### 3.2 Of an item

A collect gives each item whose work failed an `error` (kinds §3). It is the error of the item's firing where that firing failed, the error that the firing closed on `failed` with where it did, and one of these two otherwise:

| `type` | Made where |
|---|---|
| `item.upstream_failed` | the node before the collect is `upstream_failed` for the item |
| `item.skipped` | no node before the collect fired for the item |

### 3.3 Of a run

A run that ends as `failed` has one of these as its error ([record](record.md) §2.1):

| `type` | Made where | `details` |
|---|---|---|
| `run.unanswered_failure` | a firing failed, or a node that stays open closed on its `failed` port, and nothing answered for it (foundations §2.3) | `nodes`, the ids of the nodes that hold such a firing, in the document's order |
| `run.stalled` | nothing more could happen and a firing was not settled (law 9) | `nodes`, the ids of the nodes that hold such a firing, in the document's order |
| `run.no_output` | the run would complete and its output could not be worked out (foundations §2.3) | `position`, a JSON Pointer into the document to the value that could not be worked out |
| `engine.failed` | the engine itself could not go on, and the run's runner wrote the ending ([local runner](local.md) §7, [Temporal runner](temporal.md) §8) | |
| `engine.lost` | the record showed the run as running, and Temporal no longer had the run: the Temporal runner wrote the ending at a `message`, an `answer` or a `stop` for the run ([Temporal runner](temporal.md) §8) | |

### 3.4 Of a subscription

| `type` | Made where |
|---|---|
| `subscription.no_result` | an upkeep's result held nothing for a subscription that its job asked for (providers §5) |

An upkeep's job is of no kind (providers §5), so no manifest states what its work fails with. Some errors of an upkeep come from the provider's worker: the failure that the worker settles an attempt at the job with, and each `error` that the job's result gives for a subscription. Each is held to this form alone: an exact object of `type`, of `message` and of `details` or none, and the failure also of the two keys that §1 gives a failure. Its `type` is an error type written as §2 says, its `message` a text, and its `details` an object of any keys. No statement of an error type binds those `details`, a row of §3 no more than a manifest. The worker names an error type of §3 only where its row says (§2). An attempt at the job is tried as a firing's work is, and fails with an error of §3.1 where the same happened to it.

## 4. What a kind states

**A manifest states every failure of the kind's own code** in `failures`, a map from an error type to an object of two fields (manifest §3):

| Field | What it holds | |
|---|---|---|
| `description` | what went wrong where the kind fails so, for whoever reads the error | required |
| `details` | the schema of the error's `details`, which is an object's. Left out, the error has no `details` | |

A *stated failure* is what a kind's manifest states in `failures` of one error type: the error type, its description and, where it states one, the schema of its details.

**The engine validates the failure that arrives for a firing's attempt or an asked job's (machine §5.11), from a worker or from a mounted program,** as it validates a result (types §2.5). A failure passes where its error type is one that the kind's manifest states, with the details that the manifest states for it. It passes also where its error type is one of the four of §3.1 that a worker's library, the library of a mounted process or a provider makes, `attempt.crashed`, `secret.not_found`, `connection.not_found` and `given.violated`, with the details that its row states. A failure that passes settles the attempt as it said. Any other does not pass: a worker's is answered `violated` where it settled over HTTP (worker §3), and the attempt fails with `failure.violated`, keeping what the failure said of another attempt.

**The error that a process closes on `failed` with is one of its kind's too.** Where the kind's code gives the payload of `failed`, the payload is held to the errors that the kind states, and not to all that the port may emit (§5). In a turn's result it is validated with the result, and one that does not pass fails the attempt with `result.violated`. As an emission of a mounted program it arrives as an occurrence of its own, and one that does not pass becomes a closing on `failed` with `emission.violated` (types §2.5).

## 5. What an author reads and names

**The error of a node is a tagged union, told apart by its `type`** (types §2.1). Its members are the errors of §3.1 and those that the node's kind states, each an exact object. A read below `steps.<id>.error`, or below what a `failed` port emitted, is checked as any read into a tagged union is (types §2.2, rule 4): a key that no member declares is a mistake, and a key that only some declare may be missing.

**`non_retryable_error_types` names error types that an attempt of the node can fail with** (document §2): one that the node's kind states, or one of §3.1 whose last column is not empty. Of those, `attempt.no_runner` and `closing.missing` are never among them, since they are made for a mounted process alone, which takes no `retry`; and `connection.not_found` is among them only where the kind takes a connection (providers §3). The check refuses any other entry, in a node's `retry` and in the `retry` of a manifest alike (manifest §7).

**A stand-in's `error` is held to the same** ([scenario](scenario.md) §2): a scenario is refused where the `error` of a stand-in names an error type that an attempt of its node cannot fail with, or holds details that do not pass. One of a type with which the engine or a runner fails an attempt is held also to what its row says of another attempt (§3.1), as scenario §2 says.

## 6. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Its holder |
|---|---|---|
| X1 | **Every error of a run has a stated error type.** An error of a run, of a firing or of an item that the engine, a library, a provider or a runner makes has one of §3, made where its row says. One that a kind's code makes has one that the kind's manifest states | the types: §3 is one set of cases, which each build writes out whole for every client, and outside which the engine makes no error; a test for each row; and, for a kind's own, the validation of §4, under a suite over generated manifests; so far the set `EngineErrorType`, which `each_error_type_is_written_as_the_page_writes_it_and_read_back` holds to the four tables of §3, in their order and with no more, and, for a kind's own, `a_settlement_is_judged_against_what_its_kind_states`, over the failures that one kind states and one that it does not state |
| X2 | **Details are what the error type states.** Every error, but for those that a provider's worker gives of an upkeep (§3.4), holds the `details` that its error type states and no others, and none where it states none | a suite of properties over each error type of §3 and over generated manifests; so far `a_library_type_s_failure_is_validated_against_its_row`, over the four types that a library or a provider makes, `a_made_failure_holds_the_details_that_its_row_states`, over the six that a failure that the engine made may name, and `a_settlement_is_judged_against_what_its_kind_states`, over the failures that one kind states, with the `details` that it states for each, with others and with none |

## 7. Words

| Word | Meaning |
|---|---|
| **error** | what says that something failed: an error type, a message and, where it holds any, its details |
| **error type** | the fixed name of a way of failing. An error holds it under the key `type` |
| **details** | what an error holds beside its error type and its message, by keys that the error type states. §3.4 states the one exception |
| **stated failure** | what a kind's manifest states in `failures` of one error type: the error type, its description and, where it states one, the schema of its details (§4) |

*Error type* is [graphs](graphs.md)' word, said whole, since a type alone is what a value may be (types §2.1). A *failure* is [runs](runs.md)' word for the value that an attempt settles with where its work did not succeed, and a *violation* is the [types](types.md) page's (types §2.5). This page states the form of both (§1).

| Not said | Said |
|---|---|
| error code | error type |

## Why

**Why a kind states its failures.** An error type that nothing states is a text that anyone may misspell: in a rule for retries it then stops nothing, and in a guard it is never true, and no check could say so. A port's payload has a schema for the same reason (types §2.5): there is no field for a schema that nothing enforces.

**Why the engine's errors are one whole list.** A client that shows an error, and an author who branches on one, both need every case of a build before that build takes a step of a run. A list that the engine could add to in passing would be learned from failed runs.

**Why a violation is the details, and never the message.** A message is for a person, and nothing may decide by it. What reads a violation, a test, a screen or a guard, reads its keys.

**Why a failure of an unstated type keeps what it said of another attempt.** The work did fail, and its code knew whether trying again could help. What the engine cannot keep is the error type, since everything that reads a firing's error type reads a stated one.

**Why a run's error names nodes and holds no firing's error.** Several firings may have failed with nothing answering, and which failed first is the order of independent occurrences, which a run does not depend on (law 7). The nodes, in the document's order, are the same in every such order, and the record holds each firing's own error (record §2.2).

**Why "error type", and not "error code".** `type` is the key that an error has held on every page, and `non_retryable_error_types` already says the word. A second word for the same thing was one word too many.
