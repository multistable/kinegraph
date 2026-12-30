# Converting

How a document, or a scenario, of the format that came before this one becomes one of this format, and the leaf that does it: `convert`. It builds on the [document](document.md) and [scenario](scenario.md) pages, which state what is written; on the [kinds](kinds.md) page; and on the [command line](cli.md), which says what a leaf, a line and a refusal are. Its reader is whoever holds files of the old format, most often an agent.

## 1. What converting is

The *old format* is the one in which a workflow was written before this format: a JSON object whose `agent_spec_version` is `4`, with its nodes and edges under `graph`. An *old scenario* is a scenario written for such a document. *Converting* gives, for a file of the old format, the file of this format that says the same: a document (document §1) for a document, and a scenario (scenario §1) for a scenario.

**Converting a document is a matter of form.** It reads the one file and nothing else: no manifest, no lock file and no other document. It runs no check, so a converted document is one that `check` judges like any other, and may refuse: the check holds a document to more than the old format's did ([types](types.md) §2). What converting changes in meaning is little, is listed in §4, and is said of each file where it applies.

**What this format has no form for is left, and listed.** A thing of the old file to which §3 gives no form of this format stays in the new file as it stood, under the name that it had: a node keeps its old type as its `kind`, with no version, and its own fields as they stood under `with`; a guard written in CEL stays the text that it was; a field that the node's new kind does not have stays under its old name. Converting translates no CEL, since this format has none. It goes on with the rest of the file, and names each such thing in its result, with its line (§2). The check refuses each: a kind is written with its version (document §2), a guard is an expression or a predicate (document §4), and a kind's configuration takes no field that its manifest does not state (document §7, which refuses a value of a form that the page does not give its field, and a field that an object does not take). So one thing that this format cannot say keeps no other line from being converted, and the new file is not deployed until its author has written that thing in this format.

**Converting a scenario reads its document too.** An old scenario leaves to its document what this format has a scenario say: which trigger the run starts from where there are several, and what becomes of a node that it gives no stub. So a scenario is converted beside the converted document that it rehearses (§6), which the check must pass, with the lock file of its folder (manifest §5): a kind that the project's workers carry says in its manifest alone whether its work is an effect's or a process's.

**Converting a converted file changes nothing** (foundations, L15). `convert` given a document or a scenario of this format writes nothing, and is not refused: its result holds `from` and `what`, and no `to` (§2).

## 2. `convert`

**`convert <file> [--into <folder>]` converts one file of the old format.** It asks no server and reaches no network. `<file>` is a file that the invocation names (command line §5). It takes one file, so that a refusal is about that file.

It writes one file, and never the one that it read:

| The file holds | It writes |
|---|---|
| a document of the old format | `<name>.workflow.json`, where `<name>` is the document's `name` |
| an old scenario | a file of the old file's own name, its ending made `.scenario.json` where it is another: an old scenario's `name` is a sentence, and no file's name |

into the folder that `--into` names, and into the old file's own folder where none is given. Where a file stands at that path it is refused as `path_taken` (project §7): converting writes over nothing.

Its result holds:

- `from`, the old file's path, and `to`, the new file's, each as the system resolves it;
- `what`, which is `document` or `scenario`;
- `changes`, what converting changed that is more than form (§4): a list in the order of the old file, each item with its `line` in the old file, its `pointer`, a JSON Pointer into the old file, and `change`, a word of §4's table; and `count`, how many there are, since the list holds as many as fit the line (command line §10);
- `left`, what converting left as it stood, since this format has no form for it (§1): a list in the order of the old file, each item with its `line`, its `pointer` and `what`; and its `count`. `what` is `kind`, of a node to whose type §3 gives no kind; `guard`, of a guard written as a text; `field`, of a field that its node's kind does not have here; or `value`, of a value in a form that this format does not have, as an `auth` that asks for no proof is;
- `lines`, with `--out` alone: for each line of the new file, the line of the old file that it came from, so that a finding of the check about the new file can be said of the old one: a list of one whole number for each line of the new file, in their order, and 0 for a line that came from none.

It takes `--kind <type>=<kind>`, as often as there are types to name: a node of the old type `<type>`, to which §3 gives no kind, takes the kind `<kind>`, written with its version, and its own fields go under `with` as they stand. The kind is its owner's to name: a worker of the project's carries it (manifest §1). Without the option such a node is left (§1). The option names a node's `type` and no trigger's: a `source` to whose type §3 gives no kind is left. It takes `--document <file>`: the file that it converts is then an old scenario, and `<file>` is the converted document that it rehearses (§6). It takes `--out` (command line §10). Its next action is `check` of a new document, and `test` of a new scenario.

A file that is converted with something left is converted: the leaf's `ok` is `true` (command line §7), and its next action is the judge of the new file.

It is refused as command line §5 says of a file that the invocation names; as `invalid_argument`, where `--into` names no folder, or `--kind` names a type to which §3 gives a kind, or a kind that is not written as one (document §2); as `not_converted` (§5), where the file is not of the old format; as `document_refused` (command line §5), where the document that a scenario is given with is one that the check refuses; and as `write_refused`. It is not refused for what a file of the old format holds (§1).

## 3. A document, field by field

The new side of each row is the [document](document.md) page's. A trigger's output holds `event` and `matched_at` here, and no `subject`, which the old one held too: a read of it is written as any read is, and the check refuses it.

| The old document | This format |
|---|---|
| `agent_spec_version: 4`, with `graph` holding `nodes` and `edges` | `"kinegraph": 1`, with `nodes` and `edges` at the top |
| a node's `node_id` and `type` | `id`, and `kind` with its version: every kind of the old format is version `1` |
| a kind's own fields, which stood beside the node's | under `with` |
| `join_rule`; `on_error: fail_graph` | `join`, with the same six words; `on_error: fail_run` |
| a node's `label`, `description`, `when` and `timeout_seconds` | stay |
| a node's `retry`, of `maximum_attempts`, `initial_interval_seconds`, `backoff_coefficient` and `non_retryable_error_types` | `retry`, of `attempts`, `first_seconds`, `factor` and `non_retryable_error_types`. A `maximum_interval_seconds` is left as it stood (§1): a wait between attempts has no most here. |
| an edge's `source`, `target`, `source_port`, `condition` | `from`, `to`, `port`, `when` |
| an edge's `id` | nothing: an edge has no name here (`dropped`) |
| `message_edges`, each of `id`, `source`, `target`, `source_port`, `condition`, `receive` and `payload` | `messages`, each of `id`, `from`, `to`, `port`, `when`, `receive` and `payload` |
| `input_data_schema` | `input_schema`. A converted document's input is an object with the old format's three keys, `scope`, `data` and `artifacts`, so that no path into it changes |
| a `source` node, with its `source.type` | a trigger node of the kind for that type; its `input_mapping` stays, under `with` |
| `human_approval` | `approval@1` |
| a node of a type to which the table below gives no kind | left as it stood (§1), or the kind that `--kind` names for its type (§2) |
| a trigger of a type to which the table below gives no kind | left as it stood (§1) |
| a guard written in CEL, which the old format wrote as a text | left as it stood (§1) |
| a kind named `ctx_<context>_<name>` | `<context>.<name>@1` |
| `tolerated_failures`, a number: a count where it is written as an integer, a fraction where it is written with a point | `{"count": n}` or `{"fraction": f}`, since a canonical form writes `1` and `1.0` alike |
| a value written as `{"$path": "$.a.b"}` | the expression `{"$expr": "$.a.b"}` (document §4), which reads the same path. The path keeps its `$.`, and is written as the rows on a path below say |
| a value written as a text that is nothing but a path. The old format took it as a read in the fields that a kind marked for it, and as the text that it is everywhere else, so the file alone does not say which | the text that it is. Where its field takes an expression, the check refuses it and gives the expression that was meant (document §4); anywhere else it is the text that it was |
| a template, `{{ $.a.b }}` inside a text, in a field that takes a template here: an approval's `title` and `context`, an `llm`'s `prompt` and `system_prompt` | a template (document §4): the text as it stands, each slot's path written as the rows on a path below say |
| a template in a field that takes an expression and no template here, as an emit's `payload`, a call's `arguments`, a message edge's `payload` and the document's `output` do, at any depth inside them | an expression that joins the template's texts and its reads, in their order (§4, `template_joined`). Left as it stood, it would be plain text, which the check does not refuse. |
| a template in a field of a kind that this page gives no table: a kind named `ctx_<context>_<name>`, or one that `--kind` names | the text as it stands, each slot's path written as a path is. Whether a text is a template there is the kind's manifest's to say (manifest §2), which converting does not read |
| a predicate tree | a predicate (document §4), key for key: the old format writes the same 22 operators under `op`, with `conditions`, `condition`, `subject` and `value` as this one does. Its subject is written as the rows on a path below say. A subject that is no `$.` path, which the old format took as a text, is left as it stood (§1): here a subject is a path. |
| in a path, a key that is not a plain name, as a node's id with a hyphen is | the same key between backticks: `$.steps.fetch-order.output` becomes `` $.steps.`fetch-order`.output `` (document §4). |
| in a path, an index written `.0` | `[0]` |
| the sources `$.workflow.id`, `.spec_id`, `.started_at`, `.call_depth`; `$.org_name`; `$.now` and `$.now_iso` | `run.id`, `run.revision`, `run.started_at`, `run.depth`; `space`; `now` |

**A node's kind and its own fields.** The new side of each row is the [kinds](kinds.md) page's and, for `llm`, the [pack](pack.md)'s.

| The old node | This format | Its fields |
|---|---|---|
| `transform` | `transform@1` | `expression` becomes `value`, an expression |
| `switch` | `switch@1` | each case's `condition` becomes `when`; `default_port` and `mode` stay |
| `if_else` | `switch@1` (§4) | `condition` becomes the `when` of a case whose port is `true`, and `default_port` is `false`. The old node's output held `result` beside `active_ports`, and a switch's holds `active_ports` alone: a read of `result` is written as any read is, and the check refuses it, since a switch's output holds no such key |
| `map` | `map@1` | `over`, `max_items` and `max_concurrent` stay |
| `collect` | `collect@1` | `tolerated_failures` as §3's table says; `straggler_timeout_seconds` stays |
| `wait` | `wait@1` | `duration_seconds` and `until` stay |
| `emit` | `emit@1` | `emit` becomes `name`; `payload` and `data_schema` stay; `cardinality` becomes `cap`: 1 for `once`, and for `repeatable` its `max_firings`, or no `cap` where it states none. An old emit that states no `cardinality` is repeatable, and has no `cap` here: either takes 500 at most |
| `receive` | `receive@1` | `receive` becomes `name`; `data_schema` stays; `cardinality` becomes `cap`, as an emit's |
| `workflow_call` | `call@1` | `workflow` and `arguments` stay |
| `human_approval` | `approval@1` | `title` and `context` stay; `timeout_seconds` becomes `window_seconds` |
| a `source` whose type is `direct` | `on_start@1` | the old trigger holds nothing of its own, and the old format refuses it an `input_mapping`: the event is the input |
| a `source` whose type is `call` | `on_call@1` | the old trigger holds nothing of its own. An `on_call` takes no `input_mapping` (kinds §7): one that the old node holds is left as it stood (§1) |
| a `source` whose type is `webhook` | `on_webhook@1` | `slug` stays; where the old trigger states none, the new one's is the document's `name` in lower case, which is the slug that the old format gave it. `allowed_methods` becomes `methods`, and a method that is none of the three of starts §4.1 stays among them for the check to refuse. `auth` is written as starts §4.2 writes it: `{"type": "bearer", "token": {"key": "k"}}` becomes `{"bearer": {"secret": "k"}}`, and `{"type": "hmac", "secret": {"key": "k"}, ...}` becomes `{"hmac": {"secret": "k", ...}}`, its other six fields under their old names, which are this format's, with the same values where left out. An `auth` that asks for no proof, `{"type": "none"}`, and one whose credential is written into the file as a text, are left as they stood (§1): a door here takes no request without proof, and a document names a secret and never holds one. Where the old trigger states no `auth`, the new one has none, which the check refuses. `content_type` goes where it says JSON, which is what a body is read as here; any other is left as it stood, under its old name. `input_mapping` stays. The trigger's own `description` becomes the node's where the node states none, and is dropped where it states one (`dropped`) |
| what the old format stamped on a trigger: `_id`, `created_at`, `updated_at` | | nothing, and without a word: the old format wrote them, and no author did. An `_id` that does not repeat its node's id is said (`dropped`) |
| a `source` whose type is `phone_call` | `on_start@1` | the old trigger holds nothing of its own, and the old format refuses it an `input_mapping`: the event is the input. The old engine started the run itself when a call ended; here whoever takes the call starts the workflow by its name, with the call as the event (starts §1) |
| a `source` of any other type | | no kind here: left as it stood (§1) |
| `llm` | `llm@1` ([pack](pack.md) §6) | `prompt`, `system_prompt`, `max_tokens`, `temperature` and `output_schema` stay. `model` stays: the old format's three words for a model are names that the model's service writes. Where the old node states none, the new one states `claude-sonnet-4-6`, which the old format then took. The old node holds no key for the model's service, which the old engine had of its own, and an `llm` here states `api_key`, the read of a secret (document §4). Converting writes none, since the file names no secret, and the check refuses the document until its author states it. |
| `agent` | | no kind here: left as it stood (§1), or the kind that `--kind` names (§2). The old node starts a conversation that its owner keeps going outside the workflow, and this format's `agent` ([agent](agent.md)) is another thing, a loop that the engine runs |
| `agent_task` | the kind that the caller names, `--kind agent_task=<kind>` (§2) | every field of its own goes under `with`, as it stands. The old engine carried the kind itself, and here a worker of the project's does (manifest §1), under a name with a namespace, which is its owner's to choose. With none named, the node is left as it stood (§1). |
| a type named `ctx_<context>_<name>` | `<context>.<name>@1` | every field of its own goes under `with`, as it stands |
| a type that no row above names | | no kind here: left as it stood (§1), or the kind that `--kind` names (§2) |

## 4. What changes in more than form

Each is said in the result's `changes`, by its word.

| `change` | What the old file held | What the new one holds |
|---|---|---|
| `dropped` | a field that this format has none for and whose row says that it goes: of a document, `display_name`, `language`, `priority`, `terminations` and `outcome_policies` at its top, and what §3's rows name; of a scenario, what §6's rows name, `trajectory_hash` among them | nothing |
| `choice_rewritten` | an `if_else` node | a `switch` with the two ports `true` and `false` (kinds §2) |
| `index_reads` | a path's index written `[0]`, which the old engine read as a key and so read nothing | the same text, which now reads the item |
| `template_joined` | a template in a field that takes an expression and no template (§3) | an expression that joins the template's texts and its reads with `&`, in their order: `"Order {{ $.input.id }}"` becomes `{"$expr": "\"Order \" & $.input.id"}`. One slot alone is joined to an empty text, so that it gives text too: `"{{ $.input.id }}"` becomes `{"$expr": "\"\" & $.input.id"}`. The expression gives text, as the template did, and a read that gives nothing prints nothing in both. They differ in one thing: a read that gives null prints `null` in the joining, where a slot prints nothing (types §2.6) |
| `unstubbed` | of a scenario: a node with no stub, under an `on_unstubbed` whose meaning this format's one rule does not keep (§6) | no stand-in: the node is answered as scenario §2 says |

What is left as it stood (§1) is no change of this table: it is named in the result's `left`. A pattern of `matches` is written as it stands, and converting does not judge it: the check builds each pattern, and refuses one that this format's dialect does not take (document §4).

## 5. The reason of this leaf

| Reason | Code | Answers | Given where | Keys of `details` |
|---|---|---|---|---|
| `not_converted` | `invalid_input` | `caller` | the file is JSON and is no document of the old format, or is a scenario, given with `--document`, that is no old scenario or that cannot be converted beside its document | `path`, as the system resolves it; `why`: `not_old`, where it is neither; `input_by_mapping`, of a scenario whose trigger makes the run's input from its event by a mapping (§6), with `trigger`, the trigger's id |

## 6. A scenario, field by field

The new side is the [scenario](scenario.md) page's.

An old scenario names no document: it stood in a folder beside one. So a scenario is converted with the converted document that it rehearses, `convert <scenario> --document <file>`: the option says that the file is a scenario, and names the document. Converting reads that document, which the check must pass, to know its triggers and, of each node, whether it takes a stand-in and of which shape.

| The old scenario | This format |
|---|---|
| | `"scenario": 1` |
| `name`, `description` | stay |
| | `document`, the path of the document given, from the folder that the new scenario is written into |
| `input`, the run's input as the old format has it, an object of `scope`, `data` and `artifacts` | `event` (the start, below) |
| `source`, the id of the trigger that the run starts from | `trigger`, the same id. Where the old scenario names none, the old format took the first trigger of the document, and `trigger` names that one where the document has several |
| `virtual_start_at` | `at` |
| `node_stubs`, by node | `stand_ins`, by node |
| an effect's stub with `output` | the answer `{"output": …}` |
| an effect's stub with `error`, of `type` and `message` | the answer `{"error": …}`, its `type` and `message` as they stand, with `retryable` false, since the old stub failed its node in one attempt. A scenario is refused where that type is one that an attempt of its node cannot fail with (scenario §2) |
| an effect's stub's `after` | nothing: an attempt's work takes no time on the held clock (scenario §2). Said as `dropped` where it is not zero |
| an effect's stub's `recorded_from` | nothing (`dropped`) |
| a process's stub's `emissions`, each of `after`, `port`, `payload` | `emits`, each of `after_seconds`, `port`, `payload` |
| an emission's `port_id` | nothing: the old format stamped it, and no one wrote it |
| a process's stub's `terminal` of `status` `completed` or `failed`, with `after` and `payload` | one more entry of `emits`, the last, on the port of that name |
| a `terminal` of `status` `hang` | no entry: a stand-in with no closing emission leaves its firing open (scenario §2) |
| a `terminal` of `status` `crash` | one more entry of `emits`, the last, on `failed`, whose error is `closing.missing` (errors §3.1): the old engine made the kind's `failed` token for a child that ended with nothing said. |
| `deliveries`, each of `after`, `receive`, `payload` | `arrivals`, each of `after_seconds` and a `message` of `receive` and `payload` |
| `timer_policy` | nothing. `auto` is how the held clock moves (scenario §4). `step` said how a person stepped through a rehearsal, and nothing of what the run does: `dropped` |
| `on_unstubbed` | nothing of its own (a node with no stub, below) |
| `expectations.run_status` | `expect.status`, the word in small letters: `completed`, `failed`, `cancelled`, `running`. `PENDING`, `TERMINATED` and `TIMED_OUT` are words with which no rehearsal stops (scenario §5): each stays as it is written and is named in the result's `left`, as a `value` (§2), and a scenario that holds it is refused (scenario §6) |
| `expectations.firings`, each of `node`, `port`, `payload_matcher` | `expect.tokens`, each of `node`, `port`, `holds`. A matcher is a map from JSON Pointers to the values expected there, which is what `holds` is |
| `expectations.sends`, each of `edge`, `delivered`, `verdict` | `expect.receipts`, each of `edge` and `receipt` (the receipts, below) |
| `expectations.trajectory_hash` | nothing: this format has no hash of a whole path. Said as `dropped` in each scenario that carries one |
| `scaffold_notes`, `protected` | nothing (`dropped`) |

**A span of time.** The old format writes `after` as a span in the form of ISO 8601 (`PT72H`) or as seconds. `after_seconds` is its count of seconds, a part of a second with it.

**The start.** The old scenario states the run's input, and the old rehearsal took it as it stood: it gave the trigger an empty event, and applied no `input_mapping`. This format states the trigger's event, and the start's steps make the input from it (starts §2). So:

- Where the trigger that the run starts from has no `input_mapping`, the event is the input (document §5), and `event` is the old `input` as it stands. That is every `on_start` that was a `direct` trigger, and every `on_call`.
- Where it has one, converting has no event to write: no event is known from which the mapping gives that input. The scenario is not converted (`not_converted`, with the cause `input_by_mapping`), and its fix says to write the scenario's `event` by hand.

A node that reads the trigger's own output reads the event here, where the old rehearsal showed it an empty one. That is a difference of the old rehearsal from the old engine itself, and it is listed among the differences, not said by `convert`.

**A node with no stub.** The old scenario says, by `on_unstubbed`, what its rehearsal does at a node that has none: `park` leaves the node's firing open, `fail` fails it, and `auto_complete` completes it with a made-up payload. This format has one rule, scenario §2's: such a node is answered from its kind's first example, and a call stops the rehearsal. Converting writes what keeps the old scenario's meaning, for each node of the document that takes a stand-in and has no stub:

| `on_unstubbed` | an effect | a process | a call |
|---|---|---|---|
| `fail` | the answer `{"error": …}` of the type `attempt.crashed`, which every attempt then ends in, so the firing fails once its attempts are spent. The old rehearsal failed it in one attempt, with a type of its own that no kind states | one entry of `emits`, on `failed`, whose error is `closing.missing`: what the engine makes of a process whose work ended with nothing said, as the old rehearsal made the kind's own token for a child that crashed. None where the node has no `failed` port, as the old rehearsal parked it | one entry of `emits`, on `failed`, whose error is `engine.failed`, the one error of a run that states no details (errors §3.3) |
| `park` | nothing, and it is said (`unstubbed`): the format has no stand-in that leaves an attempt unanswered | `{"emits": []}`, which leaves the firing open | nothing: the rehearsal stops there, as the old one parked |
| `auto_complete` | nothing, and it is said (`unstubbed`): the kind's first example answers, where the old rehearsal gave an empty output | nothing, and it is said: the kind's first example is its one emission, where the old rehearsal closed on `completed` with a made-up payload | nothing, and it is said: the rehearsal stops there |

**The receipts.** An old entry of `sends` says `delivered`, true or false, a `verdict`, or neither. A new entry names one receipt (foundations §2.5):

| The old entry | `receipt` |
|---|---|
| `delivered: true` | `sent` |
| `verdict: guard_false` | `guard_false` |
| `verdict: render_failed` | `payload_failed` |
| `verdict: no_live_child` | `not_live` |
| `verdict: signal_failed` | `send_failed` |
| `delivered: false` and no verdict, or neither | none: the entry names no one receipt. It is left out, and said (`dropped`) |

## 7. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| G1 | **Nothing of the old file goes unsaid.** Each field of the old file stands in the new file as a row of §3 or of §6 says, goes without a word where such a row says that it does, or is named in the result: in `changes`, where converting dropped it or changed what it means, or in `left`, where it stands as it stood | a suite of properties over generated files of the old format |
| G2 | **The same file, the same result.** Converting reads the file that it is given, and for a scenario its document and that document's lock file, and nothing else: no clock, no network and no setting. The same files give the same new file, byte for byte, and the same result | a suite of properties |
| G3 | **Nothing is written over.** `convert` never writes the file that it read, and writes at no path where a file stands | a test of the leaf |

L15 of the [foundations](foundations.md) holds the rest: converting a converted document changes nothing.

## 8. Words

| Word | Meaning |
|---|---|
| **old format** | the format in which a workflow was written before this one, told by its `agent_spec_version` of `4` |
| **old scenario** | a scenario written for a document of the old format |
| **converting** | giving, for a file of the old format, the file of this format that says the same |
| **left**, of a thing of the old file | standing in the new file as it stood, since this format has no form for it, and named in the result |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| migrate, migration | converting. A store is moved from one version to the next ([versions](versions.md) §3), and `migrate` is the leaf that does it |
| legacy | the old format |
| unsupported | left, with the row of §3 that says why this format has no form for it |

## Why

**Why converting runs no check.** The check judges a document of this format, whoever wrote it. A converter with a check of its own would be a second judge, which could differ from the first. So `convert` writes the file, and `check` is its next action.

**Why what has no form is left and not refused.** A file that is refused whole for one node tells its author of that node and nothing of the rest: each mend would show the next refusal. Left as it stood and listed, every such thing is known after one invocation, the rest of the file is converted, and the check keeps the new file from being deployed until each is written in this format. The thing stays under its old name so that the check's finding points at it, and so that nothing is made up in its place.

**Why no CEL is translated.** This format has no CEL (document §4). A translation into JSONata would be a second evaluator's worth of rules, for guards that an author can write in a line, and it would have to be right about what each language does with a value that is missing.

**Why a type with no kind here takes the kind that the caller names.** A kind that a project's workers carry has a name with a namespace, which is its owner's (manifest §1). The old format gave such a type one fixed name, and no page of this format can say what a project calls its own.

**Why a scenario is converted beside its document.** The old format left to the document, and to its rehearsal's own rules, what a scenario of this format states: the trigger, the event, and what answers a node with no stand-in. Only the document says which nodes those are.

**Why a template becomes an expression where the field takes none.** There the same characters would be plain text, and the check, which sees a text where a text may stand, would not refuse it. A change that nothing shows is the one kind that converting may not make.
