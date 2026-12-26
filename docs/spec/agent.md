# An agent

One kind whose work is a model's. A node of the kind `agent` gives a model its work, the tools that it may use and the form of its result, and the model works until it gives the result or gives up. The kind is a process that takes turns ([manifest](manifest.md) §1), and it is kinegraph's own as the [pack](pack.md)'s three kinds are: a document names it with no namespace, at version `1`, the check carries its manifest, and a worker takes its turns ([worker](worker.md)). This page builds on those pages, on [the document](document.md), on [the machine](machine.md) and on [the kinds that kinegraph carries](kinds.md), and uses their words. Its turns ask for jobs and for approvals as any process's may, and what follows from each is the machine's to state (machine §5.11). This page states the kind.

## 1. The node

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `model` | the model's name, as its service writes it | required | a literal |
| `api_key` | the key for the model's service: the read of a secret | required | a secret alone |
| `instructions` | what the model is told that its work is, of at least one character once its reads are resolved | required | a template |
| `data` | a value that the model is given to work on | none | an expression |
| `tools` | the tools that the model may use (§2) | none | as a field that its kind's manifest marks with `node_kinds` takes (manifest §3) |
| `output_schema` | the schema of an object, which the result must then be | the result is text alone | a schema, and no expression |
| `outcomes` | the ports that the node states for itself, each for something that the model may report while the work goes on (§2) | none | as the field that its kind's manifest names in `node_ports` takes (manifest §3) |
| `questions` | what the model may ask a person while the work goes on, each with the schema of its answer (§4) | none | a list of the objects that §4 states, and no expression |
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

The kind states one port, `done`, which closes, and its shape gives it `failed` (manifest §3). §5 says what each emits. A node's outcomes are further ports, and none of them closes (§2).

## 2. Tools

A *tool* is a kind that the node lists in `tools`, so that its model may ask for work of that kind. `tools` is the field that the kind's manifest marks with `node_kinds`, so the document names each tool (document §2), and each item has the `kind`, `with` and `connection` that manifest §3 gives an item. The kind gives an item one field more:

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `approve` | `true` where a person must allow each use of the tool (§4), and `false` where none must | `false` | a literal |

**A tool's manifest already holds what a model needs to know of it.** Its `description` says what it does, and its `config` says what it takes. So a tool is described once, where its kind is, and the check knows every tool that a node names.

**A tool's name for the model** is its kind's name, without the version, with each character that is no letter, no digit, no `_` and no `-` written as `_`, which is all that the model's service takes. Two tools of a node never share it (§8), so a node names no kind twice, at whatever versions.

**What the model is told of a tool** is its name for the model, its kind's `description`, and the schema of what the model writes for it: the kind's `config` without the fields that the item's `with` states, and without the positions that take a secret alone ([manifest](manifest.md) §2). A turn is given each tool's `description` and `config` (worker §2). A field that the node states is the node's, and the model is not shown it.

**A use** is one time that the model asks for work by a name. The names that it is offered are each tool's name for the model, `give_up`, `submit` where the node states `output_schema`, `report` where it states an outcome (below), and `ask` where its `questions` holds an item (§4), and a use may also be by a name that the model was not offered. Each use of a tool that is taken up becomes a job of the tool's kind where no person must allow it, or once a person allowed it, unless its firing closes first, and a turn asks for that job (machine §5.11): the turn that takes the use up, or the turn that takes the answer (§4). The job's id is the one that the model's service gave the use, and what the model wrote for it is the job's `with`. A turn that did not settle asked for nothing (machine §5.4), and the job's id is the use's, so a use that is done is done once, however often its turn is tried. What the model wrote is a value that is never resolved: a model reads no secret, and nothing of the run but what it was given. A field that the model writes and the node states ends the job as machine §5.11 says, as does one that the kind does not take.

**What a use gives goes back to the model.** The payload that the job gives for `main` is the use's result. A job that ends with an error gives the model the error, with its `type`, its `message` and its `details` ([errors](errors.md) §1), so a use whose configuration did not pass is given the violation. A use of a name that the model was not offered is asked for nothing, and where the reply's uses are taken up (§3), its result says so. A tool's failure is the model's to deal with, and it never fails the agent.

**Four names more are the kind's own.** The model uses each as it uses a tool, and none is a tool and none is a job. `submit` is offered where the node states `output_schema`, and takes one value of that schema. `give_up` is always offered, and takes a `reason`, which is one of `refused`, `missing_input` and `cannot_proceed`, and a `message`. Each of those two ends the work where its value passes (§5). `report` is offered where the node states at least one outcome, and `ask` where it states at least one item in `questions` (§4). Neither ends anything.

**An outcome** is a port that the node states in `outcomes`, for something that the model may report while the work goes on. `outcomes` is the field that the kind's manifest names in `node_ports`, so each item states one port by its `name`, with the `cap` that manifest §3 gives an item, and the port emits an object with one key, `data`. The kind gives an item two fields more:

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `description` | what the model is told that the outcome is for | none | a literal |
| `data_schema` | the schema of `data` (manifest §3) | `data` is `unknown` | a schema, and no expression |

A node that states one writes, in its `with`:

```json
{
  "outcomes": [
    {"name": "refunded", "description": "A refund was made for the order.", "cap": 1,
     "data_schema": {"type": "object", "properties": {"cents": {"type": "integer"}}, "required": ["cents"]}}
  ]
}
```

The model is told each outcome's `name`, its `description` and its `data_schema`. **`report` takes an `outcome`, which is the name of one, and its `data`.** Where the name is an outcome of the node, the use holds `data`, which passes the outcome's `data_schema`, and the firing has emitted on the outcome's port fewer times than its `cap`, this turn's own emissions counted, the turn that takes the use up emits an object with that `data` on the outcome's port, and the use's result says so. Otherwise, where `report` is offered, the turn emits nothing for the use, and the use's result says why: for a `data` that does not pass, it is the violation, as it is for a `submit` that does not pass (§5). So a turn emits on an outcome's port only what passes it, and never past its cap.

## 3. Turns

A turn asks the model at most once. A turn that asks gives the model `instructions`, then `data`, written as JSON, and then the *transcript*: what the model has given back, what it was given in return, and what was said to it meanwhile (below), in order. The transcript is what the process keeps as its state, with the uses that are open, how many turns have asked the model, what those turns used, and how often the firing emitted on each outcome's port.

An agent's turn takes one event, as any process's does (machine §5.4). It sets two timers of its own, `window` and `again`:

| The event | What the turn does with it |
|---|---|
| the firing's start | sets the timer `window`, for `window_seconds` |
| a job that it asked for has ended | keeps what the job gave, or its error, as the use's result |
| an approval that it asked for a tool's use has ended | asks for the use's job where the answer is `approved`. Otherwise keeps "not allowed" as the use's result, with the person's comment where there is one |
| a question that it asked has ended | keeps the use's result: the value where the answer is `provided`; "declined" where it is `declined`, with the person's comment where there is one; and "no answer" where the question's window ended (§4) |
| the message `say` | keeps its `text` in the transcript, as what the model is given next |
| the timer `again` | nothing |
| the timer `window` | closes the firing on `failed`, with `agent.window_ended` |

**The kind takes one message, `say`:** a text that is given to the model while the agent works. Its manifest states it in `messages`, as an object with one key, `text`, a text of at least one character. It is sent, and gets its verdict, as any message of a process's own does (foundations §2.5, machine §5.8), so one that finds the node's firing not yet started, or closed, is not admitted. The model is given the `text`, and not who sent it, which a record keeps.

A `say` waits for its turn as any event does (machine §5.4), and the rule below says when the model hears of it: the turn that takes it asks the model where no use is open, and otherwise the model is asked once the last open use has its result. Either way, the model is then given the results of its uses first, and after them each `say` that a turn took since it was last asked, in the order in which they arrived. So several are given in one asking. A `say` ends nothing and answers nothing: one that arrives while a use waits for its person (§4) waits as well. One that is admitted while the turn that closes the firing is at work is taken by no turn (machine §5.4), so whoever sends a `say` cannot take it as read.

**The model is asked when nothing is open.** After a turn has done what its event asks, and where the firing is open, no use is open and the turn has not asked the model, the turn asks it. So the model is asked at the start, again once every use of its last reply has a result, and where a turn takes a `say` while no use is open. Before it asks, the turn counts: where `turns` turns have asked already, the firing closes on `failed`, with `agent.turns_spent`.

**How a reply is judged:** by the first row that holds of it.

| The reply | What follows |
|---|---|
| was cut at `max_tokens` | the firing closes on `failed`, with `agent.reply_cut`. No use of the reply is taken up |
| is none, because the model declined | the firing closes on `failed`, with `agent.refused` |
| holds `give_up`, or `submit` where it is offered | the first of its uses, in the reply's order, that is a `give_up`, or a `submit` where it is offered, is judged (§5). Each `report` of the reply, where it is offered, is taken up first, in the reply's order. No other use of the reply is taken up, and where the work goes on, each has the result "not done" |
| holds uses | each use is taken up, in the reply's order: the turn asks for its job, or first for its approval where the tool says `approve` (§4). A `report` that is offered has its result at once (§2), and so has a use of a name that the model was not offered. An `ask` that is offered asks a question, or has its result at once where it asks none (§4) |
| holds no use, and the model has ended its work | the firing closes (§5) |
| is none of these: the service ended it for a reason that no row above names, or the body that came is no reply at all | the turn's attempt fails with `llm.empty_response`, retryable. Of a body that holds no text, `llm` says the same where it states no `output_schema` (pack §6) |

A turn that has asked the model, and that leaves no use open while the work goes on, sets the timer `again` with a `duration_seconds` of 0, which fires at once (worker §3), and the turn that takes it asks the model.

**The service's answer is judged as `llm`'s table judges it** (pack §6), but where its status is 200, which is a reply. So a turn's attempt fails with `llm.rate_limited`, `llm.auth_error`, `llm.bad_request`, `llm.api_error` or `llm.unavailable` as there, with the same `details`, and the machine decides what follows, as for any turn (machine §5.3, §5.4).

**A turn that asks the model says what the asking used,** in its result's `model` (worker §3). `name` is the model's name as the service's reply gives it, and `input_tokens` and `output_tokens` are the counts of tokens that the reply gives, of what the model was given and of what it gave back. `reply` is the word for the row of the table above that judged the reply: `cut`, where it was cut at `max_tokens`; `declined`, where it is none because the model declined; `uses`, where it holds uses, `give_up` or `submit` among them or not; and `ended`, where it holds no use and the model has ended its work. The table's last row has no word: the turn's attempt fails, and a failed attempt gives nothing (machine §5.4). Where a script stands where the service is, the result's `model` holds no `name`, since no service named one, and both counts are 0.

**A script may stand where the service is.** A *script* is a file that a server in `development` is given as it starts ([settings](settings.md) §2), and it answers the turns that this server does ([local runner](local.md) §4, [Temporal runner](temporal.md) §5). Like a document, it is JSON in UTF-8, no object in it names a key twice (document §1), and it nests no deeper than 256 ([bounds](bounds.md) §1). It is an object with two fields, and both are required: `script`, the version of this format, which is `1`, and `replies`, an object. Each key of `replies` is written as a node's id is (document §2), and its value is the list of the replies for an agent's node of that id, in order. A reply is an object that may hold `text`, a text, and `uses`, a list of objects that each hold an `id`, which stands for the one that the service gives a use, and is a text as a job's is (worker §3); a `name`, a text; and `with`, an object, which stands for what the model writes for a use by that name (§2, §4). No two uses of one node's replies hold one `id`. Any other file is no script, and a start refuses it (settings §4). A key that no agent's node holds answers no turn.

Where `replies` holds a node's id, a turn of that node that asks the model sends nothing to the service. Its reply is the one whose place in the list is the count of turns that asked before it, so the first asking has the first reply, and an attempt that is made again takes the reply at the same place. The turn is given its secrets as any turn is (worker §2), so the secret that `api_key` reads must be one that the server finds, though the turn sends it nowhere. Such a reply is judged as any is (above): it was not cut, it is no decline, it ends the model's work where it holds no use, and it used no tokens. The turn counts first, as any does (above). Where the list then holds no reply at that place, the turn asks nothing, and the firing closes on `failed`, with `agent.script_spent`. A node whose id `replies` does not hold asks its service.

**What a turn settles with is a value, and has a value's bound** (bounds §1), as the result of an attempt does ([types](types.md) §2.5). It holds the state, what the turn emits, its `model` (above), and what it asks for: each use's `with`, each approval's `context` and each question's `answer_schema`. A turn that closes the firing settles with what its reports emit (§2), then its closing emission, with its `model` where it asked the model, and with a state that holds how many turns have asked the model and what those turns used, and no transcript and no use, since nothing reads the state of a closed firing again. Where what a turn would settle with would not pass that bound, whether or not the turn would close the firing, it closes the firing on `failed` instead, with `agent.transcript_full`, and settles with that closing emission, such a state and, where it asked the model, its `model` alone, so no report of its reply is emitted. Nothing here shortens a transcript.

## 4. A use that waits for a person

A tool that says `"approve": true` has each of its uses allowed by a person first. Before the turn asks for the use's job, it asks for an approval (machine §5.11), with the use's id as the approval's. Its `title` is the tool's kind, as the node writes it, and its `context` is what the model wrote for the use, as JSON. The turn gives no `window_seconds`, so the approval waits as long as an approval node that states none (kinds §6).

Where the answer is `approved`, the turn asks for the use's job. Where it is `rejected`, and where the approval's window ends, the model is given "not allowed" as the use's result, with the person's comment where there is one. A person's no is the model's to deal with, as a tool's failure is.

**The node states what the model may ask a person.** Each item of `questions` is one thing that may be asked:

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `name` | what the person is asked, a text of at least one character. The model names the item by it | required | a literal |
| `description` | what the model is told that the item is for | none | a literal |
| `schema` | the schema of the answer | required | a schema, and no expression |

A node that states one writes, in its `with`:

```json
{
  "questions": [
    {"name": "condition", "description": "What state the returned item is in.",
     "schema": {"enum": ["unopened", "used", "damaged"]}}
  ]
}
```

The model is told each item's `name`, its `description` and its `schema`. **`ask` takes a `name`, which is an item's, and a `text`, which is what the person needs to know to answer, of at least one character.** Where the `name` is an item's and the `text` is such a text, the turn that takes the use up asks a question (machine §5.11), with the use's id as the question's: its `title` is the item's `name`, its `context` is the `text`, and its `answer_schema` is the item's `schema`. The turn gives no `window_seconds`, as for a use that a person allows. Otherwise, where `ask` is offered, the turn asks nothing for the use, and the use's result says why.

What a person answers is the use's result. Where the answer is `provided`, the model is given its value, which passes the item's `schema`: a value that does not pass changes nothing, and no turn takes it (machine §5.6). Where the answer is `declined`, the model is given "declined", with the person's comment where there is one, and where the question's window ends, "no answer". Each is the model's to deal with, as a person's no is.

## 5. How the work ends

**`done`** emits an object:

| Key | What it holds |
|---|---|
| `text` | the text of the reply that ended the work, which may be empty |
| `output` | the value that `submit` took, of the type that `output_schema` states (manifest §3), and null where the node states none |
| `usage` | an object of three whole numbers: `turns`, how many turns that settled asked the model, and `input_tokens` and `output_tokens`, each summed over those turns, as each turn's reply counted them (§3) |

Where the node states no `output_schema`, a reply that holds no use and ends the model's work closes the firing on `done`. Where it states one, `submit` with a value that passes it does. A `submit` or a `give_up` whose value does not pass, `output_schema` or the form that §2 gives `give_up`, ends nothing: the violation is the use's result, and the work goes on.

**`failed`** emits an error (errors §1). The kind makes nine error types of its own:

| Error type | When | `details` |
|---|---|---|
| `agent.refused` | the model declined the work: its service said so, or the model used `give_up` with that reason | `usage`, as `done` gives it |
| `agent.missing_input`, `agent.cannot_proceed` | the model used `give_up` with that reason | `usage`, as `done` gives it |
| `agent.no_result` | the node states `output_schema`, and the model ended its work without `submit` | `usage`, as `done` gives it |
| `agent.reply_cut` | a reply was cut at `max_tokens` | `usage`, as `done` gives it |
| `agent.turns_spent` | `turns` turns had asked the model, and the work was not over | `usage`, as `done` gives it |
| `agent.window_ended` | the agent's window ended | `usage`, as `done` gives it |
| `agent.transcript_full` | what a turn would settle with would not pass a value's bound | `usage`, as `done` gives it |
| `agent.script_spent` | the script held no reply for a turn of the node that was to ask the model (§3) | `usage`, as `done` gives it |

The error's `message` is the model's own where the model gave up. The six `llm` error types of §3 are the kind's too, and the firing closes on `failed` with one of them where a turn's attempts are spent, as with any error of a failed attempt (manifest §3). The kind's manifest states the fifteen in `failures` (errors §4).

## 6. What bounds an agent

- **`turns`** bounds how many turns ask the model, and each attempt of such a turn may ask it (machine §5.4). A turn that asks nothing, because it only keeps a use's result or a `say`, counts for nothing here.
- **The agent's window** is the time that `window_seconds` states, counted from when the agent's first turn settles. The turn that takes its end closes the firing. The time that the uses take, and the time that people take to allow them or to answer a question, count in it.
- **A turn is tried as any turn is,** by the node's `retry` and `timeout_seconds` (document §2). The kind's manifest states `"timeout_seconds": 300`, since one reply may take minutes.
- **Nothing bounds what an agent uses of its model in all.** `turns` and `max_tokens` bound each part of it, and `usage` says what the turns that settled used.

## 7. In a rehearsal

A rehearsal does none of a kind's work, and an agent's is no exception: no model is asked and no tool is used. The node is answered from its stand-in as any process is ([scenario](scenario.md) §2). A script (§3) answers in a run, and a rehearsal reads none.

## 8. What the check refuses

The kind's manifest refuses most of what can be written wrongly, as any manifest does (manifest §2), and manifest §3 says what the check refuses of a tool's item. Beside that, the check refuses a node of this kind in which:

1. `output_schema` is not the schema of an object;
2. a tool's name for the model (§2) is longer than 64 characters, is another tool's of the node, or is `submit`, `give_up`, `report` or `ask`;
3. two items of `questions` hold one `name`, or an item's `schema` is not a schema.

## 9. Laws

No law has its holder yet: each cell says what kind of thing will hold its law, as [foundations](foundations.md) §4 says a cell does.

| | Law | Its holder, to come |
|---|---|---|
| M1 | **A use is done at most once.** However often a turn or an attempt is tried, and wherever the engine stops, each use of a tool that a settled turn took up is at most one job, and each use of `ask` at most one question; no use of a turn that did not settle is a job or a question at all | cases under both runners that stop the engine at every step, and count the jobs at a worker that each case holds, and the questions that each run's record shows |
| M2 | **A settled turn asks no second time.** A run that goes on after its engine stopped asks the model for no turn that had settled | the same cases, which count how often the service that each case holds is asked |
| M3 | **A model writes values alone.** Nothing that a model writes is resolved: not as the read of a secret, of the input or of a step, and not as a template | cases whose model writes what a document would read |
| M4 | **No more than `turns`.** No firing asks its model in more than `turns` turns, whatever the replies hold | a property over generated replies |
| M5 | **An outcome's port takes what passes it.** No turn emits on an outcome's port a value whose `data` does not pass the outcome's `data_schema`, and the turns of one firing emit on one no more often than its `cap`, whatever the replies hold | a property of what each turn settles with, over generated replies and generated outcomes |
| M6 | **A `say` is kept at most once.** Each `say` that a turn took stands at most once in the transcript, however often a turn or an attempt is tried and wherever the engine stops. An asking that follows gives it after the results of the uses that were open when it was taken, and each `say` after those that arrived before it | the cases of M1, with messages sent at every step |

## 10. Words

These are the agent page's own words, and no context's ([contexts](contexts.md) §3). They add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **agent** | a process whose work is a model's: the model is asked, turn after turn, until it gives a result or gives up |
| **tool** | a kind that an agent's node names, so that its model may ask for work of that kind |
| **use**, by a model | one time that the model asks for work by a name. The names that it is offered are each tool's name for the model, `give_up`, `submit` where the node states `output_schema`, `report` where it states an outcome, and `ask` where its `questions` holds an item; a use may also be by a name that the model was not offered |
| **outcome** | a port that an agent's node states, for something that its model may report while the work goes on |
| **transcript** | what the model has given back, what it was given in return, and what was said to it meanwhile, in order |
| **script** | a file of replies that stand where the model's service is, for the agent nodes whose ids it holds, on a server in `development` |
| **window**, of an agent | the time that `window_seconds` states, counted from when the agent's first turn settles. The turn that takes its end closes the firing |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| tool call, function call | a use |
| agent loop | the agent's turns |
| prompt, of an agent | instructions |
| context, of a model | the transcript |

## Why

**Why the engine asks the model, turn after turn.** An agent whose whole work was one job would be one attempt. Lost with its worker, it would be done again from the start, with every tool that it had used. Nothing of it would be in a record until it ended, and no person could allow one of its uses. Turn after turn, each reply is kept once, each use that is done is a job with a key, and a record shows the work as it goes.

**Why a tool is a kind.** A tool that was described apart from a kind would be a second description to keep true, with its own schema, its own worker and its own way to fail. A kind has each of those once. And whatever a workflow does as a node, an agent then does as a use: with the same key, the same attempts, the same place in a record, and the same check before anything runs.

**Why the node states some of a tool's fields.** A tool that needs a key or an account must not ask a model for it, and an author may want to hold a tool to one desk or one order. A field that the node states is one that the model never sees, so it can neither read it nor change it.

**Why a model writes values alone.** An expression is a read of the run and of its secrets. A document's author writes it, and whoever deploys the document answers for it. A model writes what its data and its tools' results lead it to write, and nobody answers for that. So what it writes is never resolved.

**Why the node states what may be asked.** A schema that a model wrote would be one that no check had read, and a model writes values alone (law M3): here, an item's name and what the person needs to know to answer. The node's schemas are read with the document (§8), so an author decides what a person may be asked, and in what form the answer comes. An item whose `schema` is that of a text takes any words.

**Why a tool's failure and a person's no go back to the model.** The model can do something about either: try another way, or say that it cannot go on. The agent's own failure is kept for what the model cannot mend, and a graph that routes `failed` routes only that.

**Why a `say` waits for the uses that are open.** A model that was asked while a tool was at work would answer without what the tool gives, and the model's service takes the results of a reply's uses before anything else. So a `say` joins the next asking, after those results, and none is lost for coming while a use is open.

**Why the kind checks what it reports.** An emission that did not pass its port would fail its turn's attempt (types §2.5), and the next attempt would ask the model again for a reply that it had already given. Checked by the kind, a report that does not pass is the model's to mend, as a `submit` is.

**Why a report is taken up beside a `submit`.** A model may say what it did and end its work in one reply. Were the report dropped with the reply's other uses, a graph that routes the outcome would never hear of it, and nothing would say so.

**Why declining is an error type and not a port.** A graph that had to wire a port for each way in which an agent ends without a result would wire one for each error type. It wires one, `failed`, and a node after it reads the error's `type`.

**Why no result is a failure where a schema is stated.** What reads `output` reads a value of that schema. Text in its place would be a value that nothing after the node can read as what it was promised.

**Why nothing bounds what an agent uses of its model in all.** A bound on cost needs prices, which are the service's and change. A bound on tokens in all would stop the work at a point that no author could name beforehand. `turns` and `max_tokens` are an author's to state, and each bounds a part.

**Why nothing shortens a transcript.** What a model may forget depends on the work, and no engine can decide it for every agent. An agent whose transcript outgrows its model fails as its service says, and one whose turn would settle with more than a value may hold fails by its own error type.

**Why `usage` is a sum.** What reads an agent's ports reads what the firing emits, and not the run's record: it asks what the work used as a whole. The sum is kept in the state, and the firing gives it where it closes on `done`, or on `failed` with one of the kind's own nine error types (§5). What each turn used, the record says in the turn's summary (record §2.8).

**Why a script stands under the engine, and in no rehearsal.** A rehearsal does none of a kind's work (scenario §2): a turn gives the state that its process keeps, and only the kind's code can make that. A script changes one thing, where a reply comes from. The turns, the uses, the approvals and the questions are a run's own, so a run under a script tests the workflow around the model. It shows nothing of what a model would choose.
