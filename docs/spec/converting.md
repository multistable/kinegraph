# Converting

How a document, or a scenario, of the format that came before this one becomes one of this format, and the leaf that does it: `convert`. It builds on the [document](document.md) and [scenario](scenario.md) pages, which state what is written; on the [kinds](kinds.md) page; and on the [command line](cli.md), which says what a leaf, a line and a refusal are. Its reader is whoever holds files of the old format, most often an agent.

## 1. What converting is

The *old format* is the one in which a workflow was written before this format: a JSON object whose `agent_spec_version` is `4`, with its nodes and edges under `graph`. A file whose `agent_spec_version` is the number 4 is of the old format whatever else it holds or lacks: one with no `graph` is converted to a document with no nodes, which the check refuses. An *old scenario* is a scenario written for such a document. *Converting* gives, for a file of the old format, the file of this format that says the same: a document (document §1) for a document, and a scenario (scenario §1) for a scenario.

**Converting a document is a matter of form.** It reads the one file and nothing else: no manifest, no lock file and no other document. It runs no check, so a converted document is one that `check` judges like any other, and may refuse: the check holds a document to more than the old format's did ([types](types.md) §2). What may mean something else in the new file than it meant in the old is listed in §4: what converting can tell from the file is said of each file where it applies, and what this format's engine does otherwise than the old one did, whatever the file holds, is said there once.

**What this format has no form for is left, and listed.** A thing of the old file to which §3 or §6 gives no form of this format stays in the new file as it stood, under the name that it had: a node keeps its old type as its `kind`, with no version, and its own fields as they stood under `with`; a guard written in CEL stays the text that it was; a field that the object which holds it does not have here stays under its old name. Converting does not judge every value. Where a row says which values its field takes, or writes the value otherwise, a value that is none that the row speaks of stays as it stood, in the place that the row gives its field, and is named as a `value`. A value of which no row says so is written as the rows on a value write it, in whatever form it has, and the check judges it. Where the new object has a field of that name already, the old field cannot stand beside it: it goes, and is said (`dropped`). A field of the old `graph` that no row names stays in a `graph` at the top of the new file, which holds such fields alone; and a field of a trigger's `source` that no row names, under the trigger's `with`. A trigger that is left keeps `source` as its kind, and is named at the `type` of its `source`; at its `source`, where that states no `type`; and at the node's `type`, where the node has no `source`. A node or a trigger to whose type §3 gives no kind is left so too, though this format may have a kind of its name: a row of §3 is what says that a node means here what it meant, field by field. Converting translates no CEL, since this format has none. It goes on with the rest of the file, and names each such thing in its result, with its line (§2). The check refuses each, a document's (document §7) or a scenario's (scenario §6): a kind is written with its version (document §2), a guard is an expression or a predicate (document §4), and an object takes no field that its page does not give it, and no value of a form that its page does not give the field. So one thing that this format cannot say keeps no other line from being converted, and the new file is not deployed until its author has written that thing in this format.

**Converting a scenario reads its document too.** An old scenario leaves to its document what this format has a scenario say: which trigger the run starts from where there are several, and what becomes of a node that it gives no stub. So a scenario is converted beside the converted document that it rehearses (§6), which the check must pass, with the lock file of its folder (manifest §5): a kind that the project's workers carry says in its manifest alone whether its work is an effect's or a process's.

**A file of this format is converted no further.** A file is of this format where its top holds the key by which this format states its version: `kinegraph` in a document (document §1), `scenario` in a scenario (scenario §1). `convert` given such a file writes nothing, whatever its options, and is not refused for it: its result holds `from` and `what`, and no `to` (§2). A file that holds both keys is taken as a document. So converting what was converted changes nothing, as L15 of the foundations asks of a document (§7, G4).

## 2. `convert`

**`convert <file> [--dir <folder>]` converts one file of the old format.** It asks no server and reaches no network. `<file>` is a file that the invocation names (command line §5). It takes one file, so that a refusal is about that file.

It writes one new file, and never the one that it read:

| The file holds | It writes |
|---|---|
| a document of the old format | `<name>.workflow.json`, where `<name>` is the document's `name`. Where that is no name as document §1 writes one, the file takes the old file's own name, its last `.json` made `.workflow.json` |
| an old scenario | a file of the old file's own name, its ending made `.scenario.json` where it is another: an old scenario's `name` is a sentence, and no file's name |

into the folder that `--dir` names, which it makes where it is missing, and only once nothing but the write itself can still refuse the invocation: a folder that it made stays where the write is then refused; and into the old file's own folder where none is given. Where something stands at the new file's path it is refused as `path_taken`, the reason of a path where something stands (project §7): converting writes over nothing. A run that is ended while it writes may leave a part of the new file behind: the next run is refused it as `path_taken`, and moving the part away is the fix.

Its result holds:

- `from`, the old file's path, and `to`, the new file's, each as the system resolves it;
- `what`, which is `document` or `scenario`;
- `changes`, what may mean something else in the new file than it meant in the old (§4): a list in the order of the old file, each item with `change`, a word of §4's first table; with its `line` in the old file and its `pointer`, a JSON Pointer into the old file, where the old file holds what the item is about; and with `node`, a node's id, where the item is about a node that the old scenario gives no stub (§6). And `changes_count`, how many there are, since the list holds as many as fit the line (command line §10);
- `left`, what converting left as it stood (§1): a list in the order of the old file, each item with its `line`, its `pointer` and `what`; and `left_count`, how many there are. `what` is `kind`, of a node or a trigger to whose type §3 gives no kind; `guard`, of a guard written as a text; `field`, of a field that the object which holds it does not have here; or `value`, of a value in a form that this format does not have for its place, as an `auth` that asks for no proof is;
- `lines`, with `--out` alone: for each line of the new file, the line of the old file that it came from, so that a finding of the check about the new file can be said of the old one: a list of one whole number for each line of the new file, in their order, and 0 for a line that came from none: a line that converting wrote round one value of the old file, as an `input_schema` is round the schema of the data, has that value's line; a node's `with`, the `cases` and the case that an `if_else` becomes, the `properties` of an `input_schema`, the `emits` of a stub that states no `emissions`, the `message` of an arrival, and a line that holds no single old value have 0.

Where the two lists do not fit the line, the result is given in part, with `result_cut` (command line §10): as many items of `changes` as fit, and then as many of `left`, since the check names each thing that is left, and nothing but this result names a change. No next action asks for the rest, since only the caller can name a file: the whole is had with `--out`. By then the new file stands, and the same invocation would be refused as `path_taken`, so the caller takes the new file away first, or names another folder with `--dir`.

It takes `--kind <type>=<kind>`, as often as there are types to name, each type once: a node of the old type `<type>`, to which §3 gives no kind, takes the kind `<kind>`, written with its version, and its own fields go under `with`, under their old names, their values written as §3's rows on a value say. The kind is its owner's to name: a worker of the project's carries it (manifest §1), or it is one of this format's own. Without the option such a node is left (§1). The option names a node's `type` and no trigger's: a `source` to whose type §3 gives no kind is left. A type that no node of the file has is named in vain, and nothing is refused for it.

It takes `--document <file>`: the file that it converts is then an old scenario, and `<file>` is the converted document that it rehearses (§6). `--kind` is a document's option, and is not taken beside it. It takes `--out` (command line §10), which writes as that section says, once the new file is written, and names none of the three files of the refusal below: where the file of `--out` is refused, as `write_refused`, the new file stands. Its next action is `check` of a new document, and `test` of a new scenario.

A file that is converted with something left is converted: the leaf's `ok` is `true` (command line §2), and its next action is the judge of the new file.

It is refused for the first of these that holds, in this order:

1. as `invalid_argument`, where `--kind` names a type to which §3 gives a kind, `source` among them, a type that another `--kind` names, or a kind that is not written as one (document §2); where `--kind` is given beside `--document`; or where `--dir` names a file. What the words alone show is judged first, and whether `--dir` names a file, which only the disk shows, last of these;
2. as command line §5 says of a file that the invocation names, of `<file>` and then of the file that `--document` names;
3. as `not_converted` (§5), where `<file>` is not JSON, or is JSON, is not of this format (§1) and is none that the invocation converts;
4. as `document_refused`, the reason of a document that the check refuses (command line §5), where the check refuses the document that a scenario is given with, or the lock file beside it, or, as command line §5 says of a file, where that lock file cannot be read;
5. as `not_converted`, where the scenario cannot be converted beside its document (§6);
6. as `invalid_argument`, where `--out` names the file that is converted, the document that `--document` gives, or the new file: the result would be written over it; a path is followed through its folders and links, and a file is not told by another name that the disk gives it, as a hard link does, nor is the new file told by another casing of its name, where the volume ignores case;
7. as `path_taken`;
8. as `write_refused`.

A document of the old format is refused for nothing that it holds (§1). A file of this format meets the first three of these alone: nothing more is read for it, and nothing is written.

## 3. A document, field by field

The new side of each row is the [document](document.md) page's. A trigger's output holds `event` and `matched_at` here, and no `subject`, which the old one held too: a read of it is written as any read is, and the check refuses it.

The old format holds `name`, `description`, `agent_spec_version` and `graph` at its top, with the fields that §4 names as dropped there, and everything else that this table names under `graph`: its `nodes`, its `edges`, its `message_edges`, its `output` and its `input_data_schema`. A field that stands at the other of the two places is one that no row names (§1).

| The old document | This format |
|---|---|
| `agent_spec_version: 4`, with `graph` holding `nodes` and `edges` | `"kinegraph": 1`, with `nodes` and `edges` at the top |
| `graph.schema_version` | nothing, and without a word: it said which version of the old format the file was |
| `name` | stays, and names the new file (§2). One that is no name as document §1 writes one stays as it is, and is left (§1) |
| `description` | stays |
| `graph.output` | stays, its values written as the rows on a value below say |
| a node's `node_id` and `type` | `id`, and `kind` with its version: every kind of the old format is version `1` |
| a kind's own fields, which stood beside the node's | under `with` |
| `join_rule`; `on_error` | `join`, with the same six words; `on_error`, where `fail_graph` becomes `fail_run` and `continue` stays. A node with more than one in-edge that states no `join_rule` gets `join: all_success`, which the old format took for it: this format has such a node name its join (document §2). A collect and a receive are apart: neither takes a join here, and a receive takes no `on_error` (document §7). One that states no `join_rule` gets no `join`, and a `join_rule` that one states, like an `on_error` that a receive states, is left as it stood (§1) |
| a node's `label`, `description`, `when` and `timeout_seconds` | stay. A `when` that a collect or a receive states is left as it stood (§1): neither takes one here (document §7) |
| a node's `retry`, of `maximum_attempts`, `initial_interval_seconds`, `backoff_coefficient` and `non_retryable_error_types` | `retry`, of `attempts`, `first_seconds`, `factor` and `non_retryable_error_types`. A `maximum_interval_seconds` is left as it stood (§1): a wait between attempts has no most here. |
| an edge's `source`, `target`, `source_port`, `condition` | `from`, `to`, `port`, `when` |
| an edge's `id` | nothing: an edge has no name here (`dropped`) |
| `graph.message_edges`, each of `id`, `source`, `target`, `source_port`, `condition`, `receive` and `payload` | `messages`, each of `id`, `from`, `to`, `port`, `when`, `receive` and `payload`. Where the old message edge states no `payload`, the new one states `{}`, which the old one then sent: left out here, a payload is null (document §3). Where the old message edge states no `id`, the new one has none, though this format requires one (document §3): the old format made one for it at each reading, so nothing could name it. |
| `graph.input_data_schema`, the schema of the input's `data` | `input_schema`, the schema of the whole input, which is an object with the old format's three keys, so that a path into what a start gives does not change: `{"type": "object", "properties": {"scope": {"type": "object"}, "data": S, "artifacts": {"type": "array"}}, "additionalProperties": false}`, where `S` is the old schema. It requires `data` where `S` requires a key, as the old format then refused a start by name, or by a call, that gave none, and it requires neither of the other two. Where the old document states no `input_data_schema`, `S` is `{"type": "object"}`. `S` stands as it is written. Where `S` has, at any depth, a key `$schema`, `$id`, `$ref` or `$dynamicRef`, no `input_schema` is written, and `input_data_schema` is left as it stood (§1), under its old name, as a `field`: a draft is named and an `$id` stated at a schema's root alone, and a reference resolves inside the schema that a field holds, read on its own (types §2.1), which `S` no longer is. So its author writes it for the new root |
| a `source` node, with its `source.type` | a trigger node of the kind for that type, as the table of kinds below says, with what becomes of its `input_mapping`. A trigger's own fields stand in the node's `source`, beside its `type`, and its `input_mapping` on the node. |
| a node or a trigger of a type to which the table of kinds below gives no kind | left as it stood (§1); a node takes the kind that `--kind` names for its type (§2) |
| a guard written in CEL, which the old format wrote as a text | left as it stood (§1) |
| a kind named `ctx_<context>_<name>` | `<context>.<name>@1`, where `<context>` is what stands between `ctx_` and the next `_`. A type named so whose `<context>` is no namespace here, as one that opens with a capital is, or whose `<name>` is no name after one (document §2), is left as it stood (§1), as a `kind`, or takes the kind that `--kind` names (§2) |
| `tolerated_failures`, a number: a count where it is written as an integer, a fraction where it is written with a point | `{"count": n}` or `{"fraction": f}`, since a canonical form writes `1` and `1.0` alike |

**A value.** The rows below speak of a value where the old format could read one: in a kind's own field, at any depth inside it; in a message edge's `payload`; in a trigger's `input_mapping`; and in the document's `output`. A guard is no such value, and has rows of its own. Every other text of the old file, a `description` among them, is the text that it is.

**A path** of the old format is `$.` and then keys and indexes joined by dots, each with indexes between brackets after it or with none. A key holds no white space and no control character, none of `[`, `]`, `` ` ``, `"`, `'`, `{`, `}`, `(`, `)` and `,`, and no `$`. The part at once after `$.` is a key: a text that opens with an index there, as `$.0.a` does, is no path. A text is nothing but a path where the whole of it is one. A text that opens with `$.`, holds no `{{`, and is no path was read as a path by the old engine all the same, split at each dot: it is left as it stood (§1), as a `value`, and so is an object of the one key `$path` whose value is no path.

**A slot** is `{{`, a path and `}}`, with any white space around the path. A text that holds `{{` anywhere but at the opening of a slot is left as it stood (§1), as a `value`, in whatever field it stands: the old engine failed the step that rendered a slot which is no path, and in a field that takes a template the same braces would be a read here.

| The old document | This format |
|---|---|
| a value written as `{"$path": "$.a.b"}` | the expression `{"$expr": "$.a.b"}` (document §4), which reads the same path. The path keeps its `$.`, and is written as the rows on a path below say |
| a value written as `{"$expr": "…"}`, or a `transform`'s `expression` | an expression, its text as it stands. Converting reads no JSONata: the check holds the text to what an expression may write here, and refuses a read of a source that this format does not have (document §4) |
| a value written as a text that is nothing but a `$.` path. The old format took it as a read in the fields that a kind marked for it, and as the text that it is in any other, and the file does not say which | the expression that reads it, as the first row writes one (§4, `text_read`). Where its field takes no expression, the check refuses the expression (document §4), and the text is its author's to write back |
| a template, `{{ $.a.b }}` inside a text, in a field that takes a template here: an approval's `title` and `context`, an `llm`'s `prompt` and `system_prompt` | a template (document §4): the text as it stands, each slot's path written as the rows on a path below say |
| a template in a field that takes an expression and no template here: such a field of a kind that the table below gives its fields, as an emit's `payload` and a call's `arguments` are; a message edge's `payload`; a trigger's `input_mapping`; and the document's `output` | an expression that joins the template's texts and its reads, in their order (§4, `template_joined`). Left as it stood, it would be plain text, which the check does not refuse. |
| a template anywhere else: in a field of a kind that this page does not give its fields, as a kind named `ctx_<context>_<name>` and one that `--kind` names are, or in a field that takes a literal alone | the text as it stands, each slot's path written as a path is (§4, `template_kept`). In a field that takes a template it is one, and in any other it is plain text; of a kind that a project's workers carry, its manifest says which (manifest §2), and converting does not read it |
| a predicate tree | a predicate (document §4), key for key: the old format writes the same 22 operators under `op`, with `conditions`, `condition`, `subject` and `value` as this one does. Its subject is written as the rows on a path below say. A subject that is no `$.` path, which the old format took as a text, is left as it stood (§1): here a subject is a path. |
| in a path, a key that is not a plain name, as a node's id with a hyphen is | the same key between backticks: `$.steps.fetch-order.output` becomes `` $.steps.`fetch-order`.output `` (document §4). |
| in a path, an index written `.0`, or `.-1` from the end | `[0]`, or `[-1]`, which reads the item of a list, as the old engine did. Of an object that has a key `0`, the old engine read that key, and `[0]` reads the object itself (document §4): the file does not say which the value is, and converting takes the list. At once after `$.steps.` a node's id stands, and never an index: digits there are a key. |
| the sources `$.workflow.id`, `.spec_id`, `.started_at`, `.call_depth`; `$.org_name`; `$.now` and `$.now_iso` | `run.id`, `run.revision`, `run.started_at`, `run.depth`; `space`; and `run.started_at` for each of the last two, since the old engine gave the run's start under either name all through the run, and `now` is the time of the step here (document §4). `$.input`, `$.steps` and `$.secrets` keep their names, and so does `$.event` in an `input_mapping`. The `$.subject` that an old `input_mapping` could read beside it has no source here: a read of it is written as any read is, and the check refuses it |

**A node's kind and its own fields.** The new side of each row is the [kinds](kinds.md) page's and, for `llm`, the [pack](pack.md)'s. The table speaks of each type that the documents which this page was written from hold. A node of any other type is left (§1), and its type gets a row with the first document that holds one.

| The old node | This format | Its fields |
|---|---|---|
| `transform` | `transform@1` | `expression` becomes `value`, an expression |
| `switch` | `switch@1` | each case's `condition` becomes `when`; `default_port` and `mode` stay |
| `if_else` | `switch@1` (§4) | `condition` becomes the `when` of a case whose port is `true`. `default_port` is `false` where an edge leaves the old node's `false` port, and is left out where none does: a switch names no port that leads nowhere (kinds §2). An `if_else` whose `true` port no edge leaves makes a switch whose one case the check refuses for that, and its author writes the opposite guard, on a case whose port is `false`. The old node's output held `result` beside `active_ports`, and a switch's holds `active_ports` alone: a read of `result` is written as any read is, and the check refuses it, since a switch's output holds no such key |
| `map` | `map@1` | `over`, `max_items` and `max_concurrent` stay |
| `collect` | `collect@1` | `tolerated_failures` as the first table says; `straggler_timeout_seconds` stays |
| `wait` | `wait@1` | `duration_seconds` and `until` stay |
| `emit` | `emit@1` | `emit` becomes `name`; `payload` and `data_schema` stay; `cardinality`, an object of `mode` and `max_firings`, becomes `cap`: 1 where its `mode` is `once`, or where it states no `mode`, which the old format took as `once`; and where its `mode` is `repeatable`, its `max_firings`, or no `cap` where it states none. An old emit that states no `cardinality` is repeatable, and has no `cap` here: either takes 500 at most. A `cardinality` of any other form, a `max_firings` beside `once` among them, which the old format refused, is left as it stood (§1), as a `value` |
| `receive` | `receive@1` | `receive` becomes `name`; `data_schema` stays; `cardinality` becomes `cap`, as an emit's |
| `workflow_call` | `call@1` | `workflow` stays. `arguments` becomes `{"scope": {"$expr": "$.input.scope"}, "data": A}`, where `A` is the old arguments, written as the rows on a value say, and `{}` where the old node states none: the old call gave its callee those as the `data` of its input, with the calling run's own `scope`, and a call here gives the whole input (kinds §5). `ports` goes (`dropped`): a call states none here, and has a port for each emit of its callee that an edge leaves (kinds §5) |
| `human_approval` | `approval@1` | `title` and `context` stay; `timeout_seconds` becomes `window_seconds` |
| a `source` whose type is `direct` | `on_start@1` | the old trigger holds nothing of its own, and the old format refuses it an `input_mapping`: the event is the input |
| a `source` whose type is `call` | `on_call@1` | the old trigger holds nothing of its own. An `on_call` takes no `input_mapping` (kinds §7): one that the old node holds is left as it stood (§1) |
| a `source` whose type is `webhook` | `on_webhook@1` | `slug` is written in lower case, which is how the old format read it; where the old trigger states none, the new one's is the document's `name` in lower case, which is the slug that the old format gave it. `allowed_methods` becomes `methods`; a method that is none of the three of starts §4.1 stays among them, and is left (§1). `auth` is written as starts §4.2 writes it: `{"type": "bearer", "token": {"key": "k"}}` becomes `{"bearer": {"secret": "k"}}`, and `{"type": "hmac", "secret": {"key": "k"}, ...}` becomes `{"hmac": {"secret": "k", ...}}`, its other six fields under their old names, which are this format's, with the same values where left out. An `auth` that asks for no proof, `{"type": "none"}`, and one whose credential is written into the file as a text, are left as they stood (§1), as is an `auth` of any other form: a door here takes no request without proof, and a document names a secret and never holds one. Where the old trigger states no `auth`, the new one has none, which the check refuses. `content_type` goes without a word where it is `application/json`, which is what a body is read as here; any other is left as it stood (§1), under its old name. `input_mapping` becomes `{"data": M}`, where `M` is the old mapping, written as the rows on a value say: the old mapping gave the `data` of the input, and a mapping here gives the whole input (document §5). Where the old trigger states none, the new one states `{}`: the old engine gave such a run no `data`, and a trigger that states no mapping takes its event as the input here. The trigger's own `description` becomes the node's where the node states none, and is dropped where it states one (`dropped`) |
| what the old format stamped on a trigger: `_id`, which it also wrote as `id`, `created_at`, `updated_at` | | nothing, and without a word: the old format wrote them, and no author did. An `_id` or an `id` that does not repeat its node's id is said (`dropped`) |
| a `source` whose type is `phone_call` | `on_start@1` | the old trigger holds nothing of its own, and the old format refuses it an `input_mapping`: the event is the input. The old engine started the run itself when a call ended, with an input, and gave the call apart from it, as the trigger's event. Here whoever takes the call starts the workflow by its name (starts §1), with that input, and the call is no part of it: where a workflow reads the call, its starter gives it under a key of `data`, which is its author's to name |
| a `source` of any other type | | it has no row here: left as it stood (§1) |
| `llm` | `llm@1` ([pack](pack.md) §6) | `prompt`, `system_prompt`, `max_tokens`, `temperature` and `output_schema` stay. `model` stays, whatever it states: the old format's three words for a model are names that the model's service writes. Where the old node states none, the new one states `claude-sonnet-4-6`, which the old format then took. The old node holds no key for the model's service, which the old engine had of its own, and an `llm` here states `api_key`, the read of a secret (document §4). Converting writes none, since the file names no secret, and the check refuses the document until its author states it. |
| `agent` | | it has no kind here: left as it stood (§1), or the kind that `--kind` names (§2). The old node starts a conversation that its owner keeps going outside the workflow, and this format's `agent` ([agent](agent.md)) is another thing, a loop that the engine runs |
| `agent_task` | the kind that the caller names, `--kind agent_task=<kind>` (§2) | every field of its own goes under `with`, as §2 says of `--kind`. The old engine carried the kind itself, and here a worker of the project's does (manifest §1), under a name with a namespace, which is its owner's to choose. With none named, the node is left as it stood (§1). |
| a type named `ctx_<context>_<name>` | `<context>.<name>@1` | every field of its own goes under `with`, under its old name, its values written as the rows on a value say |
| a type that no row above names, `http_request` and `webhook` among them, though this format has kinds of those two names ([pack](pack.md) §3, §4) | | it has no row here: left as it stood (§1), or the kind that `--kind` names (§2), as `--kind http_request=http_request@1` does |

**A field that the old file leaves out is left out,** and means what it meant. A field of the old format's own that the file states as `null` is taken as left out, but for those that this paragraph names next: there `null` said that nothing was stated. In these a `null` is not taken so, and stays, as a `value` (§1): a document's `name` and `graph`, and the `nodes` of its `graph`; a node's `node_id`; the `expression` of a `transform`, the `cases` of a `switch` and the `port` and the `condition` of each of them, the `condition` of an `if_else`, the `over` of a `map`, the `emit` of an `emit`, the `receive` of a `receive`, the `workflow` of a `workflow_call`, the `title` of a `human_approval` and the `prompt` of an `llm`; an edge's `source` and `target`; a message edge's `id`, `source`, `target` and `receive`; the `conditions`, the `condition` and the `subject` of a predicate whose operator takes it; and of a scenario, its `name`, the `type` and the `message` of a stub's `error`, an emission's `port`, a delivery's `receive`, the `node` of an entry of `firings` and the `edge` of an entry of `sends`. A `null` for a node's `type`, for a trigger's `source` or for the `type` of that is a type that has no row, and the node or the trigger is left (§1), as a `kind`. A `null` that a predicate's operator compares with, its `value`, is a value, and stays. A `null` inside a value, as the rows on a value speak of one, is a value, and stays. The rule speaks of the fields that this page names. A node's own fields that no row names, which go under `with` under their old names, keep a `null`, as a value: those of a node that is left (§1), of a type named `ctx_<context>_<name>`, and of a type whose kind `--kind` names. This format gives each of these the value that the old format gave it where it was left out: a node's `retry`, `timeout_seconds` and `on_error`, and its `join` where it takes one and has one in-edge or none; a switch's `mode`; a map's `max_items` and `max_concurrent`; a collect's two fields; an approval's window; an `llm`'s `max_tokens` and `temperature`; and a webhook trigger's methods. What would change by being left out is written out, as the rows above say: the document's `input_schema`, the `join` of a node that takes one and has more than one in-edge, a call's `arguments`, a message edge's `payload`, a webhook trigger's `slug` and its `input_mapping`, and an `llm`'s `model`.

## 4. What may mean something else

What converting can tell from the file is said in the result's `changes`, by its word.

| `change` | What the old file held | What the new one holds |
|---|---|---|
| `dropped` | a field that this format has none for and whose row says that it goes: of a document, `display_name`, `language`, `priority`, `terminations` and `outcome_policies` at its top, and what §3's rows name; of a scenario, what §6's rows name, `trajectory_hash` among them; and a field that is left where the new object has one of its name (§1) | nothing |
| `choice_rewritten` | an `if_else` node | a `switch` with the port `true`, and `false` where an edge leaves it (kinds §2) |
| `index_reads` | a path's index written `[0]`, which the old engine read as a key and so read nothing | the same text, which now reads the item |
| `text_read` | a value written as a text that is nothing but a `$.` path (§3) | the expression that reads the path. It is what the old file meant wherever the old format read the text, and not where the old format took it as a text |
| `template_joined` | a template in a field that takes an expression and no template (§3) | an expression that joins the template's texts and its reads with `&`, in their order: `"Order {{ $.input.id }}"` becomes `{"$expr": "\"Order \" & $.input.id"}`. One slot alone is joined to an empty text, so that it gives text too: `"{{ $.input.id }}"` becomes `{"$expr": "\"\" & $.input.id"}`. The expression gives text, as the template did, and a read that gives nothing prints nothing in both. It differs from the old template in what is no text: null, which the old engine printed as nothing and a joining prints as `null`; and a number, a list or an object, which the old engine printed in Python's writing and a joining prints in JSON's, a number of more than 15 significant digits rounded to 15, inside a list or an object too |
| `template_kept` | a template in a field of which converting does not know what it takes (§3) | the same text, which is a template where its field takes one, and plain text where it does not |
| `answered_otherwise` | of a scenario: a node with no stub, under an `on_unstubbed` whose meaning for that node this format does not keep; or a process's stub that closes on `completed` and states no `payload` (§6) | what §6 says of the node, or of the stub. For a node with no stub, the item names the node, as `node`, and has the `line` and the `pointer` of `on_unstubbed` where the old scenario states it. For a stub, it has the `line` and the `pointer` of the stub's `terminal`, or of the stub where it states none |

What is left as it stood (§1) is no change of this table: it is named in the result's `left`. A pattern of `matches` is written as it stands, and converting does not judge it: the check builds each pattern, and refuses one that this format's dialect does not take (document §4).

**What holds of every file is said once, here, and in no result.** It is what this format's engine does otherwise than the old one did, whatever the file holds:

| | The old engine | This format |
|---|---|---|
| a read that gives nothing, as a value or as a part of one | null, under its key or at its place in a list | nothing: the key or the item is left out (types §2.6). So a `transform` whose expression gives nothing has no `value`, where the old one had a null. A graph's `output`, a trigger's `input_mapping` and a message edge's `payload` cannot be left out as wholes: the check refuses one that may be missing whole (types §2.3) |
| a slot whose read gives a number, a list or an object | Python's writing of it | JSON's (types §2.6) |
| `now` in an expression's text | the run's start | the time of the step (document §4). Converting reads no JSONata, so the text stays, and `run.started_at` is the run's start |
| the run's start, as a text | Python's ISO form, which ends in `+00:00`; and in a slot that read `$.now`, Python's writing of a date, with a space where the `T` stands | this format's one text for an instant, which ends in `Z` (types §2.6) |
| an error's `type` | a word of the old engine's: `activity.exhausted` of an effect whose attempts ran out, `callee_error` of a call that failed | the kind's own word, or one of errors §3.1. A guard or an expression that compares the old word is converted as it stands. No error here has that word as its `type`, so the comparison tells no error from another: one for equality is false of every error, and one for difference is true of every one. A `non_retryable_error_types` that names one is refused by the check (errors §5) |
| a guard that compares a boolean with a number; a pattern of `matches` that ends in `$` | `true` equals 1 and `false` equals 0, for `equals`, `in` and their `not_` twins; `$` is found before a last line break too | a boolean equals no number; `$` is found at the end of the text alone, as the crate reads a pattern (document §4) |
| an emit whose payload does not pass its `data_schema` | sent all the same: the schema was held of no payload | the firing fails, with `emission.violated` (kinds §5) |
| the event of a trigger that a start by name or a call fired | the `data` of the input | the whole input (document §5): a read below it finds `data` one key further down. Of an `on_start`, to which converting gives no `event_schema`, the event is `unknown`, and the check refuses a read below it until its author states one (types §2.2) |
| what the engine adds to the input | a `scope` that it worked out for a run that a webhook started; a null `data` and an empty `artifacts` where a start gave none; and, beside the three keys, a view of what the run was bound to, as `subject` | nothing: the input is what the start gave, or what the trigger's mapping gives. A read below `scope`, which is a loose object here, or of a key that the input does not have, is refused by the check (types §2.2). A run with no data has no `data` here, where the old one had a null. So a guard over that `data` answers as of a subject that is missing, where the old one answered as of a null (document §4): `exists` and `is_null`, among others, answer otherwise |
| a request at a webhook's door whose mapping gives no input that the schema takes | a run with no `data` | no run: the start is refused (starts §2) |
| a start by name that states `data` as null | as a start that gives no `data` | refused (starts §2): the old format had every `input_data_schema` state `type: object`, so the `input_schema` takes an object there, and no null. A start with no data leaves the key out |
| a schema that names no draft | read as Draft 7 | read as the 2020-12 draft, which within the type language differs from Draft 7 in what stands beside a `$ref` alone (types §2.1) |
| in a rehearsal, an entry of `expectations.firings` | held of a firing of its node, whatever became of the firing, with the firings of the root region in the order of the document's nodes | the entry of `expect.tokens` that it becomes holds of a token that its node emitted, in the order in which the tokens came (scenario §5). So an entry that names a node which was skipped or which failed, and a list in another order, show a difference |
| in a rehearsal, an `input` with no `data`, under a schema that requires a key | a run: the old check held the `data` to the schema only where it was stated | no run: the start is refused (starts §2), as any start is that gives no `data` there |
| in a rehearsal, the source that was `$.org_name` | the organisation's name | `rehearsal`, since a converted scenario states no `space` (scenario §1) |

## 5. The reason of this leaf

| Reason | Code | Answers | Given where | Keys of `details` |
|---|---|---|---|---|
| `not_converted` | `invalid_input` | `caller` | the file that `convert` is given is text and cannot be converted: it is no JSON, it is none that the invocation converts, or it is a scenario that cannot be converted beside its document | `path`, as the system resolves it; and `why`. `not_json`, where the file is not JSON, names a key twice, or nests deeper than a file may (document §7), with `line` and `column`, each counted from 1, a column in code points (types §3), where it stops being such a file. `not_old`, where the file is JSON, is not of this format (§1) and is none that the invocation converts: given without `--document`, it is no document of the old format, and the fix says that a scenario is converted with `--document`; given with it, it is no old scenario (§6): it holds `agent_spec_version`, as a document of the old format does, or it is no object. `input_by_mapping`, of a scenario whose trigger makes the run's input from its event by a mapping (§6), with `trigger`, the trigger's id |

## 6. A scenario, field by field

The new side is the [scenario](scenario.md) page's.

An old scenario names no document: it stood in a folder beside one. So a scenario is converted with the converted document that it rehearses, `convert <scenario> --document <file>`: the option says that the file is a scenario, and names the document. A scenario of this format holds `scenario` (scenario §1), and any other object that holds no `agent_spec_version` is taken as an old scenario. Converting reads the document, which the check must pass, to know its triggers and, of each node, its kind's namespace, whether it takes a stand-in and of which shape.

| The old scenario | This format |
|---|---|
| | `"scenario": 1` |
| `name`, `description` | stay |
| | `document`, the path of the document given, from the folder that the new scenario is written into |
| `input`, the run's input as the old format has it, an object of `scope`, `data` and `artifacts` | `event` (the start, below), in whatever form it has |
| `source`, the id of the trigger that the run starts from | `trigger`, the same id. Where the old scenario names none, the old format took the first trigger of the document, and `trigger` names that one where the document has several |
| `virtual_start_at` | `at`. Left out, it stays out, and the run starts at the instant that scenario §1 gives: the old rehearsal then started at an instant of its caller's choosing |
| `node_stubs`, by node | `stand_ins`, by node |
| a stub's `type`, whatever it holds | nothing, and without a word: a stand-in's shape is its node's kind's (scenario §2) |
| an effect's stub with `output` | the answer `{"output": …}` |
| an effect's stub with `error`, of `type` and `message` | the answer `{"error": …}`, its `type` written as an error's type is (below) and its `message` as it stands, with `retryable` false, since the old stub failed its node in one attempt. A scenario is refused where that type is one that an attempt of its node cannot fail with (scenario §2) |
| an effect's stub with neither `output` nor `error`, or with both | with neither, the answer `{"output": {}}`, which is what the old rehearsal answered; with both, its error, which is what the old rehearsal answered with, and the `output` goes (`dropped`) |
| an effect's stub's `after` | nothing: an attempt's work takes no time on the held clock (scenario §2). It goes without a word where it is zero, and is said where it is not (`dropped`) |
| an effect's stub's `recorded_from` | nothing (`dropped`) |
| a process's stub's `emissions`, each of `after`, `port`, `payload` | `emits`, each of `after_seconds`, `port`, `payload` |
| an emission's `port_id` | nothing, and without a word: the old format stamped it, and no one wrote it |
| a process's stub's `terminal` of `status` `completed` or `failed`, with `after` and `payload` | one more entry of `emits`, the last, on the port of that name. On `failed`, the `type` of its `payload` is written as an error's type is (below) |
| a process's stub that states no `terminal` | as a `terminal` of `completed` with no `after` and no `payload`, which is what the old format took it for |
| a `terminal` of `completed` or `failed` that states no `payload` | on `completed`, the entry with no `payload`: the old rehearsal made up a payload that fits the port, or for a call an empty object, and here an empty object stands (scenario §2). Of a process's stub that is said (`answered_otherwise`); a call's gives an empty object in both. The scenario's check holds it to the port's schema, and to no schema on a call's `completed` (scenario §2). On `failed`, the entry that the table of a node with no stub writes under `fail`, for a process or for a call (below): the old rehearsal made an error up |
| a `terminal` of `status` `hang` | no entry: a stand-in with no closing emission leaves its firing open (scenario §2). An `after` beside it goes without a word: the old rehearsal read none there |
| a `terminal` of `status` `crash`, with `after` | one more entry of `emits`, the last, which is the entry that the table of a node with no stub writes under `fail`, for a process or for a call (below): the old engine made the kind's own `failed` token for a child that ended with nothing said |
| a stub of a node that takes no stand-in here, as an approval node does | left as it stood (§1), as a `field`. An approval is answered by an arrival (scenario §3), at an instant counted from the run's start, where the old stub counted from its firing's: converting has no instant to write. The scenario's check refuses a stand-in that its node does not take (scenario §6) |
| `deliveries`, each of `after`, `receive`, `payload` | `arrivals`, each of `after_seconds` and a `message` of `receive` and `payload`. Where the old delivery states no `payload`, the message states `{}`, which the old one then sent |
| `timer_policy` | nothing. `auto` goes without a word: it is how the held clock moves (scenario §4). `step` said how a person stepped through a rehearsal, and nothing of what the run does (`dropped`) |
| `on_unstubbed` | nothing of its own (a node with no stub, below) |
| `expectations.run_status` | `expect.status`, the word in small letters: `completed`, `failed`, `cancelled`, `running`. `PENDING`, `TERMINATED` and `TIMED_OUT` are words with which no rehearsal stops (scenario §5): each stays as it is written and is named in the result's `left`, as a `value` (§2), and a scenario that holds it is refused (scenario §6) |
| `expectations.firings`, each of `node`, `port`, `payload_matcher` | `expect.tokens`, each of `node`, `port`, `holds`. A matcher is a map from JSON Pointers to the values expected there, which is what `holds` is, and a matcher of any other form is carried as it stands. What a matcher holds at `/type` of a node's error is written as an error's type is (below). The entries stay in their order, and this format reads them otherwise than the old one did (§4) |
| `expectations.sends`, each of `edge`, `delivered`, `verdict` | `expect.receipts`, each of `edge` and `receipt` (the receipts, below) |
| `expectations.trajectory_hash` | nothing: this format has no hash of a whole path. Said as `dropped` in each scenario that carries one |
| `scaffold_notes`, `protected` | nothing (`dropped`) |

**A field left out, and one stated as `null`,** are as in a document (§3): a field of the old scenario's own that is stated as `null` is taken as left out, and a `null` inside an `input`, a payload or a matcher is a value, and stays. The `data` of an `input` is itself such a field of the old format's own: stated as `null`, it is left out, as the old format took a run with no data.

**An error's type.** The old format's error types named no owner, and the same kind states them with its namespace here (errors §2). So an error type of one word is written with the namespace of its node's kind before it, where that kind has one: `sold_out`, of a node of the kind `shop.pack@1`, becomes `shop.sold_out`. The rule holds of three things: the `type` of an effect's stub's `error`; the `type` of the `payload` of a process's stub whose `terminal` is `failed`; and what a `payload_matcher` holds at the pointer `/type`, where its entry names the node and the port that stands for the node's failure, `error` of an effect and `failed` of a process. One word is a text in the form of one part of an error type (errors §2), and every other value stands as it is, a type that holds a dot among them. The namespace is that of the node's kind in the converted document, whichever of a type's row and `--kind` gave the kind (§3, §2). Nothing is said of it, as nothing is said of a type that becomes a kind.

**A span of time.** The old format writes `after` as a span in the form of ISO 8601 (`PT72H`) or as seconds. `after_seconds` is its count of seconds, a part of a second with it. A span that counts in years or months has no one count of seconds: it is left as it stood (§1), as a `value`.

**The start.** The old scenario states the run's input, and the old rehearsal took it as it stood: it gave the trigger an empty event, and applied no `input_mapping`. This format states the trigger's event, and the start's steps make the input from it (starts §2). So:

- Where the trigger that the run starts from has no `input_mapping`, the event is the input (document §5), and `event` is the old `input` as it stands, but for a `data` that it states as `null`, which is left out (above). That is every `on_start` and every `on_call` that converting writes.
- Where it has one, as every `on_webhook` that converting writes has (§3), converting has no event to write: no event is known from which the mapping gives that input. The scenario is not converted (`not_converted`, with the cause `input_by_mapping`), and its fix says to write the scenario's `event` by hand.

A node that reads the trigger's own output reads the event here, where the old rehearsal showed it an empty one. In that the old rehearsal differed from the old engine itself, and `convert` says it of no scenario.

**A node with no stub.** The old scenario says, by `on_unstubbed`, what its rehearsal does at a node that has none: `park` leaves the node's firing open, `fail` fails it, and `auto_complete` completes it with a made-up payload. Left out, it is `park`. This format has one rule, scenario §2's: such a node is answered from its kind's first example, and a call stops the rehearsal. Converting writes what keeps the old scenario's meaning, for each node of the document that takes a stand-in and has no stub, and says of each node where it cannot (`answered_otherwise`):

| `on_unstubbed` | an effect | a process | a call |
|---|---|---|---|
| `fail` | the answer `{"error": …}` of the type `attempt.crashed`, with `retryable` false, and the `message` "The old rehearsal failed this node with an error of its own.", so that the firing fails in one attempt, as the old rehearsal failed it. The old one gave an error type of its own, which no kind states | one entry of `emits`, on `failed`, whose error is `closing.missing`, with the same `message`. No kind states that type, so the firing closes on `failed` with `emission.violated` (types §2.5): it fails where the old rehearsal failed it, which gave the kind's own token for a child that crashed | one entry of `emits`, on `failed`, whose error is `engine.failed`, with the same `message`, an error of a run that states no details and that either runner writes (errors §3.3): the called run is taken to have ended as `failed` (scenario §2) |
| `park` | nothing, and it is said: the format has no stand-in that leaves an attempt unanswered, and the kind's first example answers | `{"emits": []}`, which leaves the firing open | `{"emits": []}`, which leaves the firing open |
| `auto_complete` | nothing, and it is said: the kind's first example answers, where the old rehearsal gave an empty output | nothing, and it is said: the kind's first example is its one emission, where the old rehearsal closed on `completed` with a payload that it made up | one entry of `emits`, on `completed`, with no payload: the called run's output is an empty object, as the old rehearsal had it |

An `on_unstubbed` that is none of the three words stays under its old name, as a `value` (§1), and nothing is written for the nodes that have no stub. So does one of the three, where `node_stubs` is no object: converting cannot tell which nodes have no stub.

An approval node takes no stand-in, and the table has no column for it. With no arrival to answer it, it closes on `timed_out` when its window ends (scenario §3), as it did in the old rehearsal, which kept an approval's window whatever the scenario said. Nothing is written for it, and nothing is said.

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
| G1 | **Nothing of the old file goes unsaid.** Each field of the old file stands in the new file as a row of §3 or of §6 says, goes without a word where such a row says that it does, or is named in the result: in `changes`, where converting dropped it or where it may mean something else in the new file, or in `left`, where it stands as it stood | a suite of properties over generated files of the old format: `nothing_of_an_old_document_goes_unsaid`, `nothing_of_an_old_scenario_goes_unsaid`, beside a document of effects and of nodes that take no stand-in, and `nothing_of_a_stub_of_a_process_or_a_call_goes_unsaid`, beside nodes of either named by hand |
| G2 | **The same invocation, the same result.** Converting reads the file that it is given, and for a scenario its document and that document's lock file, and nothing else: no clock, no network and no setting. The same invocation over the same files at the same paths, with nothing at the new file's path, gives the same new file, byte for byte, and the same result | a suite of properties, `the_same_invocation_gives_the_same_file_and_the_same_result` |
| G3 | **The new file is written over nothing.** It is never the file that was read, and `convert` writes it at no path where something stands. Nor is the result that `--out` asks for written over the file that was read, the document given, or the new file, where the path that the option gives leads to it through folders and links | two tests of the leaf, `the_new_file_is_written_over_nothing` and, of `--out` naming each of the three, `the_result_is_written_over_no_file_of_its_invocation`; and one of the program, `the_file_of_out_is_none_that_convert_reads_or_writes` |
| G4 | **A file of this format is converted no further.** `convert` given a document or a scenario of this format writes nothing, whatever its options, and is not refused for it | two tests of the leaf, `a_document_of_this_format_is_converted_no_further` and `a_scenario_of_this_format_is_converted_no_further` |

L15 of the [foundations](foundations.md) says of a document what G4 holds the leaf to: converting what was converted changes nothing.

## 8. Words

| Word | Meaning |
|---|---|
| **old format** | the format in which a workflow was written before this one, told by its `agent_spec_version` of `4` |
| **old scenario** | a scenario written for a document of the old format |
| **converting** | giving, for a file of the old format, the file of this format that says the same |
| **left**, of a thing of the old file | standing in the new file as it stood, since this format has no form for it or this page gives it none, and named in the result |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| migrate, migration | converting. A store is moved from one version to the next ([versions](versions.md) §3), and `migrate` is the leaf that does it |
| legacy | the old format |
| unsupported | left, with the row of §3 that says why this format has no form for it |

## Why

**Why converting runs no check.** The check judges a document of this format, whoever wrote it. A converter with a check of its own would be a second judge, which could differ from the first. So `convert` writes the file, and `check` is its next action.

**Why what has no form is left and not refused.** A file that is refused whole for one node tells its author of that node and nothing of the rest: each mend would show the next refusal. Left as it stood and listed, every such thing is known after one invocation, the rest of the file is converted, and the check keeps the new file from being deployed until each is written in this format. The thing stays under its old name so that the check's finding points at it, and so that nothing is made up in its place.

**Why a type may have no row, though this format has a kind of its name.** A row says that a node means here what it meant in the old format, field by field, and a test holds it to that. A row that no document needs would be a promise that nothing tries. So a type that none of the known documents holds is left and listed, as a thing with no form is, and `--kind` gives it a kind where its author has one for it.

**Why no CEL is translated.** This format has no CEL (document §4). A translation into JSONata would be a second evaluator's worth of rules, for guards that an author can write in a line, and it would have to be right about what each language does with a value that is missing.

**Why a type with no kind takes the kind that the caller names.** A kind that a project's workers carry has a name with a namespace, which is its owner's (manifest §1). The old format gave such a type one fixed name, and no page of this format can say what a project calls its own.

**Why a scenario is converted beside its document.** The old format left to the document, and to its rehearsal's own rules, what a scenario of this format states: the trigger, the event, and what answers a node with no stand-in. Only the document says which nodes those are.

**Why a text that is nothing but a path becomes a read, and a template an expression where the field takes none.** Left as they stood, each could become plain text where the old format read it, and the check, which sees a text where a text may stand, would not refuse it. Written as an expression, a read is right wherever the old format read the text; where it did not, the check refuses an expression in a field that takes none, and the result names each one either way. A change that nothing shows is the one kind that converting may not make.
