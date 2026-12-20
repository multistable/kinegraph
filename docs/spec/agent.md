# An agent

One kind whose work is a model's. A node of the kind `agent` gives a model its work, the tools that it may use and the form of its result, and the model works until it gives the result or gives up. The kind is a process that takes turns ([manifest](manifest.md) §1), and it is kinegraph's own as the [pack](pack.md)'s three kinds are: a document names it with no namespace, at version `1`, the check carries its manifest, and a worker takes its turns ([worker](worker.md)). This page builds on those pages, on [the document](document.md), on [the machine](machine.md) and on [the kinds that kinegraph carries](kinds.md), and uses their words. Its turns ask for jobs and for approvals as any process's may, and what follows from each is the machine's to state (machine §5.11). This page states the kind.

## 1. The node

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `model` | the model's name, as its service writes it | required | a literal |
| `api_key` | the key for the model's service: the read of a secret | required | an expression |
| `instructions` | what the model is told that its work is, of at least one character once its reads are resolved | required | a template |
| `data` | a value that the model is given to work on | none | an expression |
| `tools` | the tools that the model may use (§2) | none | as a field that its kind's manifest marks with `node_kinds` takes (manifest §3) |
| `output_schema` | the schema of an object, which the result must then be | the result is text alone | a schema, and no expression |
| `turns` | the most turns in which the model is asked (§6), from 1 to 200 | 25 | a literal |
| `window_seconds` | the agent's window (§6), in seconds, within the bounds of an approval's window (kinds §6) | 86,400, one day | a literal |
| `max_tokens` | the most that the model may give back in one reply, from 1 to 64,000 | 4,096 | a literal |

The model's service is the one that `llm` asks, and `model` has no value where it is left out, as there (pack §6).

```json
{
  "kinegraph": 1,
  "name": "returns",
  "description": "Decide what a return needs, and refund it where a person allows.",
  "input_schema": {
    "type": "object",
    "properties": {"order_id": {"type": "string"}, "note": {"type": "string"}},
    "required": ["order_id", "note"],
    "additionalProperties": false
  },
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "triage", "kind": "agent@1",
     "with": {
       "model": "claude-sonnet-5-5",
       "api_key": {"$expr": "secrets.anthropic"},
       "instructions": "Decide what this return needs. Read the order before you refund anything.",
       "data": {"$expr": "input"},
       "tools": [
         {"kind": "shop.order@1"},
         {"kind": "shop.refund@1", "approve": true, "with": {"order_id": {"$expr": "input.order_id"}}}
       ],
       "output_schema": {
         "type": "object",
         "properties": {"action": {"enum": ["refund", "repair", "reject"]}, "reason": {"type": "string"}},
         "required": ["action", "reason"]
       },
       "turns": 20
     }}
  ],
  "edges": [{"from": "start", "to": "triage"}],
  "output": {"action": {"$expr": "steps.triage.output.output.action"}}
}
```

The model may read an order and refund one. The node gives each refund its order, and the model writes the rest of what a refund takes (§2). A person allows each refund first (§4).

The kind states one port, `done`, which closes, and its shape gives it `failed` (manifest §3). §5 says what each emits.

## 2. Tools

A *tool* is a kind that the node lists in `tools`, so that its model may ask for work of that kind. `tools` is the field that the kind's manifest marks with `node_kinds`, so the document names each tool (document §2), and each item has the `kind`, `with` and `connection` that manifest §3 gives an item. The kind gives an item one field more:

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `approve` | `true` where a person must allow each use of the tool (§4), and `false` where none must | `false` | a literal |

**A tool's manifest already holds what a model needs to know of it.** Its `description` says what it does, and its `config` says what it takes. So a tool is described once, where its kind is, and the check knows every tool that a node names.

**A tool's name for the model** is its kind's name, without the version, with each character that is no letter, no digit, no `_` and no `-` written as `_`, which is all that the model's service takes. Two tools of a node never share it (§8), so a node names no kind twice, at whatever versions.

**What the model is told of a tool** is its name for the model, its kind's `description`, and the schema of what the model writes for it: the kind's `config` without the fields that the item's `with` states, and without the positions that the pack keeps for the read of a secret ([pack](pack.md) §7). A turn is given each tool's `description` and `config` (worker §2). A field that the node states is the node's, and the model is not shown it.

**A use** is one time that the model asks for work by a name. The names that it is offered are each tool's name for the model, `give_up`, and `submit` where the node states `output_schema` (below), and a use may also be by a name that the model was not offered. Each use of a tool that is taken up becomes a job of the tool's kind where no person must allow it, or once a person allowed it, unless its firing closes first, and a turn asks for that job (machine §5.11): the turn that takes the use up, or the turn that takes the answer (§4). The job's id is the one that the model's service gave the use, and what the model wrote for it is the job's `with`. A turn that did not settle asked for nothing (machine §5.4), and the job's id is the use's, so a use that is done is done once, however often its turn is tried. What the model wrote is a value that is never resolved: a model reads no secret, and nothing of the run but what it was given. A field that the model writes and the node states ends the job as machine §5.11 says, as does one that the kind does not take.

**What a use gives goes back to the model.** The payload that the job gives for `main` is the use's result. A job that ends with an error gives the model the error, with its `type`, its `message` and its `details` ([errors](errors.md) §1), so a use whose configuration did not pass is given the violation. A use of a name that the model was not offered is asked for nothing, and where the reply's uses are taken up (§3), its result says so. A tool's failure is the model's to deal with, and it never fails the agent.

**Two names more are the kind's own.** The model uses each as it uses a tool, and neither is a tool and neither is a job. `submit` is offered where the node states `output_schema`, and takes one value of that schema. `give_up` is always offered, and takes a `reason`, which is one of `refused`, `missing_input` and `cannot_proceed`, and a `message`. Each ends the work where its value passes (§5).

## 3. Turns

A turn asks the model at most once. A turn that asks gives the model `instructions`, then `data`, written as JSON, and then the *transcript*: what the model has given back and what it was given in return, in order. The transcript is what the process keeps as its state, with the uses that are open, how many turns have asked the model, and what those turns used.

An agent's turn takes one event, as any process's does (machine §5.4). It sets two timers of its own, `window` and `again`:

| The event | What the turn does with it |
|---|---|
| the firing's start | sets the timer `window`, for `window_seconds` |
| a job that it asked for has ended | keeps what the job gave, or its error, as the use's result |
| an approval that it asked for has ended | asks for the use's job where the answer is `approved`. Otherwise keeps "not allowed" as the use's result, with the person's comment where there is one |
| the timer `again` | nothing |
| the timer `window` | closes the firing on `failed`, with `agent.window_ended` |

The kind takes no message, since its manifest states no `messages`. So no turn takes one, and a message for its firing gets its verdict as one does for any process that takes no message of its name (foundations §2.5, machine §5.8).

**The model is asked when nothing is open.** After a turn has done what its event asks, and where the firing is open, no use is open and the turn has not asked the model, the turn asks it. So the model is asked at the start, and again once every use of its last reply has a result. Before it asks, the turn counts: where `turns` turns have asked already, the firing closes on `failed`, with `agent.turns_spent`.

**How a reply is judged:** by the first row that holds of it.

| The reply | What follows |
|---|---|
| was cut at `max_tokens` | the firing closes on `failed`, with `agent.reply_cut`. No use of the reply is taken up |
| is none, because the model declined | the firing closes on `failed`, with `agent.refused` |
| holds `give_up`, or `submit` where it is offered | the first of its uses, in the reply's order, that is a `give_up`, or a `submit` where it is offered, is judged (§5). No other use of the reply is taken up, and where the work goes on, each has the result "not done" |
| holds uses | each use is taken up, in the reply's order: the turn asks for its job, or first for its approval where the tool says `approve` (§4). A use of a name that the model was not offered has its result at once |
| holds no use, and the model has ended its work | the firing closes (§5) |
| is none of these: the service ended it for a reason that no row above names, or the body that came is no reply at all | the turn's attempt fails with `llm.empty_response`, retryable. Of a body that holds no text, `llm` says the same where it states no `output_schema` (pack §6) |

A turn that has asked the model, and that leaves no use open while the work goes on, sets the timer `again` with a `duration_seconds` of 0, which fires at once (worker §3), and the turn that takes it asks the model.

**The service's answer is judged as `llm`'s table judges it** (pack §6), but where its status is 200, which is a reply. So a turn's attempt fails with `llm.rate_limited`, `llm.auth_error`, `llm.bad_request`, `llm.api_error` or `llm.unavailable` as there, with the same `details`, and the machine decides what follows, as for any turn (machine §5.3, §5.4).

**What a turn settles with is a value, and has a value's bound** ([bounds](bounds.md) §1), as the result of an attempt does ([types](types.md) §2.5). It holds the state, what the turn emits, and what it asks for: each use's `with` and each approval's `context`. A turn that closes the firing settles with its closing emission and with a state that holds how many turns have asked the model and what those turns used, and no transcript and no use, since nothing reads the state of a closed firing again. Where what a turn would settle with would not pass that bound, whether or not the turn would close the firing, it closes the firing on `failed` instead, with `agent.transcript_full`, and settles as any turn that closes the firing does. Nothing here shortens a transcript.

## 4. A use that a person allows

A tool that says `"approve": true` has each of its uses allowed by a person first. Before the turn asks for the use's job, it asks for an approval (machine §5.11), with the use's id as the approval's. Its `title` is the tool's kind, as the node writes it, and its `context` is what the model wrote for the use, as JSON. The turn gives no `window_seconds`, so the approval waits as long as an approval node that states none (kinds §6).

Where the answer is `approved`, the turn asks for the use's job. Where it is `rejected`, and where the approval's window ends, the model is given "not allowed" as the use's result, with the person's comment where there is one. A person's no is the model's to deal with, as a tool's failure is.

## 5. How the work ends

**`done`** emits an object:

| Key | What it holds |
|---|---|
| `text` | the text of the reply that ended the work, which may be empty |
| `output` | the value that `submit` took, of the type that `output_schema` states (manifest §3), and null where the node states none |
| `usage` | an object of three whole numbers: `turns`, how many turns that settled asked the model, and `input_tokens` and `output_tokens`, each summed over those turns |

Where the node states no `output_schema`, a reply that holds no use and ends the model's work closes the firing on `done`. Where it states one, `submit` with a value that passes it does. A `submit` or a `give_up` whose value does not pass, `output_schema` or the form that §2 gives `give_up`, ends nothing: the violation is the use's result, and the work goes on.

**`failed`** emits an error (errors §1). The kind makes eight error types of its own:

| Error type | When | `details` |
|---|---|---|
| `agent.refused` | the model declined the work: its service said so, or the model used `give_up` with that reason | `usage`, as `done` gives it |
| `agent.missing_input`, `agent.cannot_proceed` | the model used `give_up` with that reason | `usage`, as `done` gives it |
| `agent.no_result` | the node states `output_schema`, and the model ended its work without `submit` | `usage`, as `done` gives it |
| `agent.reply_cut` | a reply was cut at `max_tokens` | `usage`, as `done` gives it |
| `agent.turns_spent` | `turns` turns had asked the model, and the work was not over | `usage`, as `done` gives it |
| `agent.window_ended` | the agent's window ended | `usage`, as `done` gives it |
| `agent.transcript_full` | what a turn would settle with would pass a value's bound | `usage`, as `done` gives it |

The error's `message` is the model's own where the model gave up. The six `llm` error types of §3 are the kind's too, and the firing closes on `failed` with one of them where a turn's attempts are spent, as with any error of a failed attempt (manifest §3). The kind's manifest states the fourteen in `failures` (errors §4).

## 6. What bounds an agent

- **`turns`** bounds how many turns ask the model, and each attempt of such a turn may ask it (machine §5.4). A turn that only keeps a use's result asks nothing and counts for nothing here.
- **The agent's window** is the time that `window_seconds` states, counted from when the agent's first turn settles. The turn that takes its end closes the firing. The time that the uses take and the time that people take to allow them count in it.
- **A turn is tried as any turn is,** by the node's `retry` and `timeout_seconds` (document §2). The kind's manifest states `"timeout_seconds": 300`, since one reply may take minutes.
- **Nothing bounds what an agent uses of its model in all.** `turns` and `max_tokens` bound each part of it, and `usage` says what the turns that settled used.

## 7. In a rehearsal

A rehearsal does none of a kind's work, and an agent's is no exception: no model is asked and no tool is used. The node is answered from its stand-in as any process is ([scenario](scenario.md) §2).

## 8. What the check refuses

The kind's manifest refuses most of what can be written wrongly, as any manifest does (manifest §2), and manifest §3 says what the check refuses of a tool's item. Beside that, the check refuses a node of this kind in which:

1. `api_key` is anything but the read of a secret;
2. `output_schema` is not the schema of an object;
3. a tool's name for the model (§2) is longer than 64 characters, is another tool's of the node, or is `submit` or `give_up`.

## 9. Laws

No law has its holder yet, and the change that builds a holder names it in this table.

| | Law | Its holder, to come |
|---|---|---|
| A1 | **A use is done at most once.** However often a turn or an attempt is tried, and wherever the engine stops, each use of a tool that a settled turn took up is at most one job; no use of a turn that did not settle is a job at all | cases under both runners that stop the engine at every step, and count the jobs at a worker that each case holds |
| A2 | **A settled turn asks no second time.** A run that goes on after its engine stopped asks the model for no turn that had settled | the same cases, which count how often the service that each case holds is asked |
| A3 | **A model writes values alone.** Nothing that a model writes is resolved: not as the read of a secret, of the input or of a step, and not as a template | cases whose model writes what a document would read |
| A4 | **No more than `turns`.** No firing asks its model in more than `turns` turns, whatever the replies hold | a property over generated replies |

## 10. Words

These are the agent page's own words, and no context's ([contexts](contexts.md) §3). They add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **agent** | a process whose work is a model's: the model is asked, turn after turn, until it gives a result or gives up |
| **tool** | a kind that an agent's node names, so that its model may ask for work of that kind |
| **use**, by a model | one time that the model asks for work by a name. The names that it is offered are each tool's name for the model, `give_up`, and `submit` where the node states `output_schema`; a use may also be by a name that the model was not offered |
| **transcript** | what the model has given back and what it was given in return, in order |
| **window**, of an agent | the time that `window_seconds` states, counted from when the agent's first turn settles. The turn that takes its end closes the firing |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| tool call, function call | a use of a tool |
| agent loop | the agent's turns |
| prompt, of an agent | instructions |
| context, of a model | the transcript |

## Why

**Why the engine asks the model, turn after turn.** An agent whose whole work was one job would be one attempt. Lost with its worker, it would be done again from the start, with every tool that it had used. Nothing of it would be in a record until it ended, and no person could allow one of its uses. Turn after turn, each reply is kept once, each use that is done is a job with a key, and a record shows the work as it goes.

**Why a tool is a kind.** A tool that was described apart from a kind would be a second description to keep true, with its own schema, its own worker and its own way to fail. A kind has each of those once. And whatever a workflow does as a node, an agent then does as a use: with the same key, the same attempts, the same place in a record, and the same check before anything runs.

**Why the node states some of a tool's fields.** A tool that needs a key or an account must not ask a model for it, and an author may want to hold a tool to one desk or one order. A field that the node states is one that the model never sees, so it can neither read it nor change it.

**Why a model writes values alone.** An expression is a read of the run and of its secrets. A document's author writes it, and whoever deploys the document answers for it. A model writes what its data and its tools' results lead it to write, and nobody answers for that. So what it writes is never resolved.

**Why a tool's failure and a person's no go back to the model.** The model can do something about either: try another way, or say that it cannot go on. The agent's own failure is kept for what the model cannot mend, and a graph that routes `failed` routes only that.

**Why declining is an error type and not a port.** A graph that had to wire a port for each way in which an agent ends without a result would wire one for each error type. It wires one, `failed`, and a node after it reads the error's `type`.

**Why no result is a failure where a schema is stated.** What reads `output` reads a value of that schema. Text in its place would be a value that nothing after the node can read as what it was promised.

**Why nothing bounds what an agent uses of its model in all.** A bound on cost needs prices, which are the service's and change. A bound on tokens in all would stop the work at a point that no author could name beforehand. `turns` and `max_tokens` are an author's to state, and each bounds a part.

**Why nothing shortens a transcript.** What a model may forget is a question of the work, and no engine can answer it for every agent. An agent whose transcript outgrows its model fails as its service says, and one whose turn would settle with more than a value may hold fails by its own error type.

**Why `usage` is a sum.** A record keeps the attempts of a process's newest turn alone (record §2.3), so the turns before it leave no trace of their own there. The sum is kept in the state, and the firing gives it where it closes on `done`, or on `failed` with one of the kind's own eight error types (§5).
