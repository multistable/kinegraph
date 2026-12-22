# The document

How a workflow is written: the one file, its nodes, its edges and message edges, the forms in which a value is written, how a run gets its input, and what it returns. This page builds on the [foundations](foundations.md) and on [types](types.md), and uses their words. The foundations say what each part does in a run, and the types page says what each value may be. This page says how each part is written, and what the check refuses in a document before it looks at a type.

## 1. The file

A workflow is stated by one file, its *document*. The file is JSON in UTF-8, and no object in it names a key twice. A document is an object with these fields:

| Field | What it holds | |
|---|---|---|
| `kinegraph` | the version of this format, which is `1` | required |
| `name` | the workflow's name in its space: groups of lower-case letters and digits, joined by single hyphens | required |
| `description` | what the workflow is for | |
| `input_schema` | the schema of a run's input (§5) | |
| `nodes` | the nodes, as a list (§2) | required |
| `edges` | the edges (§3) | |
| `messages` | the message edges (§3) | |
| `output` | what a run returns (§6) | |

```json
{
  "kinegraph": 1,
  "name": "refunds",
  "description": "Refund an order, and hold a large refund for a day first.",
  "input_schema": {
    "type": "object",
    "properties": {"order_id": {"type": "string"}, "cents": {"type": "integer"}},
    "required": ["order_id", "cents"],
    "additionalProperties": false
  },
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "route", "kind": "switch@1",
     "with": {"cases": [{"port": "large", "when": {"$expr": "input.cents > 10000"}}], "default_port": "small"}},
    {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 86400}},
    {"id": "refund", "kind": "shop.refund@1", "join": "any_success", "retry": {"attempts": 3},
     "with": {"order_id": {"$expr": "input.order_id"}, "cents": {"$expr": "input.cents"}}}
  ],
  "edges": [
    {"from": "start", "to": "route"},
    {"from": "route", "port": "large", "to": "hold"},
    {"from": "hold", "to": "refund"},
    {"from": "route", "port": "small", "to": "refund"}
  ],
  "output": {"refund_id": {"$expr": "steps.refund.output.refund_id"}}
}
```

**Every field is one that something reads.** An object of a document takes the fields that this page names for it, or that its kind's manifest names under `with`, and the check refuses any other. A document holds no note that the engine carries and never reads.

**The schema of the file.** `contracts/schemas/document.v1.json` states, as JSON Schema, the fields of §1 to §3 and the form of each, and the forms of §4 that a field may hold: a literal, an expression and a guard. Under `with` it takes an expression and a guard at any position, since the kind says where one may stand: an expression by its manifest's `x-takes` ([manifest](manifest.md) §2), a guard by its row of the [kinds](kinds.md) page (§2). The check refuses one where none may (§7). `manifest.v1.json` and `lock.v1.json` beside it do the same for a manifest and a lock file ([manifest](manifest.md) §1, §5). Each is written from the engine's own types (types §3), as the check `schemas` holds, so an editor or another language may read it. What a schema cannot state, such as two nodes that share an id, the check refuses (§7).

**The canonical form.** RFC 8785 gives every JSON value one written form: its keys in one order, each number and each text written in one way, and no space between. A document's canonical form is the document written so, and its *digest* is the SHA-256 of that form. Two files with one canonical form are one document. The form changes how a document is written and nothing of what it says. A field that is left out is not filled in, so a document that writes a default and one that leaves it out are two documents that mean the same. A schema stays in the draft that it was written to. A list keeps its order. The order of `nodes` is part of what a document means, because the commands of one step come in it (foundations §2.4).

## 2. Nodes

`nodes` holds at least one node. A node is an object with these fields:

| Field | What it holds | |
|---|---|---|
| `id` | the node's name in its document: letters, digits, `_` and `-` | required |
| `kind` | the node's kind and its version | required |
| `label` | a short name for people, of 120 characters at most | |
| `description` | what the node is for | |
| `join` | one of the six joins (foundations §2.2). A collect and a receive take none (§7). Any other node with more than one in-edge names it, and left out on one with one in-edge or none, it is `all_success` | |
| `when` | the node's own guard (§4). A collect and a receive take none (§7) | |
| `on_error` | `fail_run`, which it is where left out, or `continue` (foundations §2.3) | |
| `retry`, `timeout_seconds` | how the node's work is tried again, and how long one attempt may take | where the kind's work is done in attempts |
| `connection` | the name of the connection that the node acts under, or listens on ([providers](providers.md) §3) | where the kind's manifest takes one |
| `with` | the node's configuration: what its kind takes | |

Everything that a kind defines stands under `with`, and the kind's manifest says what `with` takes (types §2.7), or, for a kind that has none, its page ([manifest](manifest.md) §1). So a field of a kind is never taken for one of the fields above, and a new field here breaks no kind.

**A kind is named `name@version`.** The name may open with a *namespace*, which is a lower-case letter and then lower-case letters, digits and `_`, with a dot after it. A name with no namespace is one of kinegraph's own, and has no dot. After the namespace the name is 1 to 128 of letters, digits, `_`, `.` and `-`. The version is 1 to 64 of the same characters. Both are compared exactly as written. A document *names* the kind of each of its nodes, and each kind that a node's configuration lists in the field that the node's kind's manifest marks with `node_kinds` (manifest §3). The check takes a document together with the manifests of the kinds that it names, and refuses one that names a kind which it neither carries nor has a manifest for (manifest §1).

**`retry`** holds any of six fields. Each that is left out takes what the kind's manifest says, and where the manifest says nothing, the value here:

| Field | What it holds | Left out |
|---|---|---|
| `attempts` | how many attempts the work gets, an integer from 1 to 4,294,967,295. `1` means that it is never tried again | 3 |
| `first_seconds` | the wait before the second attempt, a number of seconds of 0 or more | 1 |
| `factor` | what each later wait is multiplied by, a number of 1 or more | 2 |
| `non_retryable_error_types` | the error types after which no further attempt is made, as a list of texts. Each is one that an attempt of the node can fail with ([errors](errors.md) §5) | none |
| `exhausted` | what follows the last failed attempt: `fail`, or `hold`, which makes the firing a held firing | `fail` |
| `hold_seconds` | how long a held firing waits for a person, its window: an integer of seconds from 60 to 2,592,000 | 259,200 |

`timeout_seconds` is an integer of seconds from 1 to 4,294,967,295, and is 60 where the node and its manifest both leave it out. A node of a mounted process states no `retry`, since its work is tried once. Its manifest always states `timeout_seconds`, and the node may state its own, which holds for it in place of its manifest's (manifest §1).

## 3. Edges and message edges

An edge is an object with these fields:

| Field | What it holds | |
|---|---|---|
| `from` | the id of the node whose port the edge leaves | required |
| `port` | that port. Left out, it is `main` | |
| `to` | the id of the node that the edge enters | required |
| `when` | the edge's guard (§4) | |

An edge has no id. Its `from`, `port` and `to` name it, and no two edges share all three. Two edges may join one pair of nodes where they leave two ports.

A message edge (foundations §2.5) is an object with these fields:

| Field | What it holds | |
|---|---|---|
| `id` | the message edge's name in its document, written as a node's id is | required |
| `from`, `port` | the port that sends, as on an edge | `from` is required |
| `to` | the id of a call node | required |
| `receive` | the name of a receive that the called workflow offers | required |
| `payload` | the message's payload, as a value (§4). Left out, it is null | |
| `when` | the message edge's guard (§4) | |

A message edge has an id because each of its messages gets a receipt, and a receipt says which edge it is of. What a message edge reads, in its guard and in its payload, it reads as an edge leaving the same port would (types §2.2). Whether `receive` names a receive of the called workflow, and whether the payload fits it, is checked where the callee is known, which is at a deployment (types §2.7).

## 4. Values

A value is written in one of four forms. The types page says where each may stand and what it gives (types §2.4). This section says how each is written.

**A literal** is any JSON value but an object with the key `$expr`, and gives itself.

**An expression** is an object with the one key `$expr`, whose value is the text in JSONata: `{"$expr": "input.cents / 100"}`. A field of a node's configuration takes an expression where its kind's manifest says so. Three fields take one whatever the kind: a message edge's `payload`, a trigger's `input_mapping`, and the document's `output`. A guard may be one too. The check refuses an expression anywhere else. Where a field takes an expression, so does each position inside a literal object or list that is written there:

```json
{"headers": {"x-order": {"$expr": "input.order_id"}, "accept": "application/json"}}
```

Such an object or list has the type of one that an expression builds from the same keys or items (types §2.4). The check holds a literal at a position, and each literal part of such an object or list, to the whole schema at its position, where the language of types reaches that position (types §2.1). What a schema says beside that position is the run's to hold (types §2.5).

Data that must carry a key `$expr` is built by an expression, which may give an object any key.

A text is never read as an expression. In a field that takes one, a literal text that opens with `$.` and is nothing but a path from a source, such as `"$.input.order_id"`, is refused, and the finding gives the expression that was meant.

**An expression works from what it reads, and from nothing else.** It makes no function: it writes no `function`, and no partial application, which makes a function out of another. It names none of JSONata's functions that evaluate a text, read a clock or draw at random, which are `$eval`, `$now`, `$millis`, `$random` and `$shuffle`: not to call one, and not to pass one on or give it another name. `$toMillis` is called with one argument alone, written between its parentheses, and stands nowhere in the right operand of a `~>`, which gives the function that it calls one more; it is never passed on or given another name. With a second argument, a picture, it takes from the clock each part of a date above the largest that the picture gives. With one argument, a date and a time that state no offset are read in UTC, whatever the zone of the machine that evaluates the expression. Every other function of JSONata's may be called, passed to another as it is, or given another name. The time is the source `now`, which the step gives (below). So the same reads give the same value, wherever and whenever an expression is evaluated, which the machine needs of everything that it works out (foundations, L1). A guard in CEL calls the functions of CEL's standard definitions and no others: none of an extension library, and none of the engine's own. None of those reads a clock or draws at random.

**An expression writes neither `??` nor `?:`.** A condition in parentheses says what either would: `($exists(a) ? a : b)` for `a ?? b`, and `(a ? a : b)` for `a ?: b`. The check refuses both (§7).

**A template** is text with *slots*. A slot is a path between `{{` and `}}`, with any spaces around it: `"Order {{ input.order_id }}"`. A template stands in a text field that its kind marks as taking one, and there every `{{` opens a slot. In any other field the same characters are plain text. A template has no way to write `{{` as text. A field that takes a template takes an expression too, and a text that must hold those characters is built by one.

**A predicate** is an object with a key `op`, and is written only as a guard. Three operators join other predicates, and the rest test one *subject*, which is a path:

| `op` | Beside it | True when |
|---|---|---|
| `and`, `or` | `conditions`: two predicates or more | each holds; at least one holds |
| `not` | `condition`: one predicate | it does not hold |
| `equals`, `not_equals` | `subject`, and `value`: a literal | the subject equals the value. A missing subject equals null alone |
| `greater_than`, `greater_than_or_equal`, `less_than`, `less_than_or_equal` | `subject`, and `value`: a number or a text | the subject is there, has the value's type, and stands so to it |
| `in`, `not_in` | `subject`, and `value`: a list of literals | the subject is there and is one of them |
| `contains`, `not_contains` | `subject`, and `value`: a literal | the subject is a text that holds the value, a text, within it; or a list that holds the value as an item; or an object that has the value as a key |
| `starts_with`, `ends_with` | `subject`, and `value`: a text | the subject is a text that starts, or ends, with it |
| `matches` | `subject`, and `value`: a pattern | the subject is a text in which the pattern is found |
| `exists`, `not_exists` | `subject` | the subject is there, null or not |
| `is_null`, `is_not_null` | `subject` | the subject is there and is null; it is there and is not null |
| `is_truthy`, `is_falsy` | `subject` | the subject is there and is none of null, false, zero, empty text, an empty list and an empty object |

Each row says when its first operator is true. A second operator that opens with `not_` is true exactly where the first is false, and so is `is_falsy` where `is_truthy` is false. `is_not_null` is the exception that its row states: it and `is_null` are both false of a subject that is missing. Two values are equal as the types page says of values: a boolean equals no number, and text equals no number (types §2.6). A pattern is a regular expression as Rust's `regex` crate reads one, which has no look-around and no back-reference.

**A guard** is written under the field `when`, wherever it stands: on a node, on an edge, on a message edge, and on each case of a choice. It is an expression that gives a boolean, a predicate, or text in CEL, which is written as an expression is, with a second key: `{"$expr": "input.cents > 10000", "lang": "cel"}`. `lang` is `jsonata` where it is left out, and only a guard may say `cel`.

**A path** is written as JSONata writes one, in every form: keys joined by dots, and an index into a list between brackets, as in `steps.fetch.output.items[0].id`. A key that is not a plain name stands between backticks, and a node's id with a hyphen in it is such a key: `` steps.`fetch-order`.output.total ``. `true`, `false`, `null` and `undefined` are such keys too: where one stands bare, JSONata reads each of the first three as a value, and the engine reads the last as no value. At the start of a path, `$` names the whole of what the path reads from, so `$.input.cents` and `input.cents` are one path. An expression may hold a path inside a step of another, as a filter does: there `$` is the item that the step is at, and `$$` names the whole of what the expression is given, wherever it stands. Only an expression has such steps, so only an expression writes `$$`. Where this page says no more, a path is read as JSONata reads one: a negative index counts from the end of its list, and an index into a value that is no list takes the value as a list of one. A path starts at one of these *sources*:

| Source | What it reads |
|---|---|
| `input` | the run's input |
| `steps.<id>.output` | what the node with that id emitted, on a port that reaches the reader. Types §2.2 says on which, where several do, and which ports reach the graph's output |
| `steps.<id>.successful`, `.skipped`, `.upstream_failed` | how that node's firing settled, each as a boolean |
| `steps.<id>.error` | the error of a firing that failed ([errors](errors.md) §1): a tagged union, told apart by its `type`, of the errors that the node can fail with (errors §5). It is null of any other firing |
| `now` | the time of the step in which the read is made, as an instant |
| `run` | the run, an exact object with four keys, each always there: its `id`, a text; the `revision` that it runs, a text; `started_at`, the instant at which it started; and its `depth`, an integer, which counts the calls above it |
| `space` | the name of the run's space |
| `secrets.<name>` | a secret, by name, which is written as a space's name is ([principals](principals.md) §1). The machine carries the name alone, so a secret is read only where the work is done outside the machine (below) |
| `event` | a trigger's event. A trigger's `input_mapping` reads it (§5), and so does the `key` of a trigger that takes one ([starts](starts.md) §4.1, [providers](providers.md) §2), and nothing else |

A read of a secret is the whole of an expression, as in `{"$expr": "secrets.shop_key"}`, and it stands in the configuration of a node whose work is done outside the machine: an effect or a process. The machine has no value to work anything out with, so it reads a secret nowhere else: not inside a longer expression, not in a template or a guard, and not in the configuration of a node whose work the machine does itself. The position has the type text, and the library that the work is written with fills it: a worker's, or that of a mounted process ([worker](worker.md) §2, §5). A position that its kind's manifest says takes a secret alone holds such a read and nothing else ([manifest](manifest.md) §2).

**A read names a source.** A path inside a step of another starts at the item that the step is at, and so reads within the source of that path. Any other path starts at the key of a source, or names none. Nor is the whole of what an expression is given a value that an expression takes. Where `$` names that whole, and wherever `$$` stands, the key of a source follows it at once, as in `$.input` and `$$.input`: no index, no filter and no parenthesis stands between them. Neither `*` nor `**` stands at the whole. Nor does a call take anything from there. JSONata lets many of its functions take the value that a call stands at as their first argument: where the call writes fewer arguments than the function requires, and where those that it writes fit the parameters after the first and not those from the first (types §2.4). A call that stands at the whole is neither: it writes every argument that its function requires, counting the one that a `~>` gives, and each fits the parameter at the place where it is written. It is written as the own name of one of JSONata's functions with its arguments, since the check follows neither a name that the expression binds nor any other expression to the function that it holds. An expression writes no `%` as a step of a path: that step reads what holds the value that it is at, and so can climb out of a source. Where a step has to read the value that holds it, the expression binds that value to a name before the step, as `input.orders.( $order := $; lines.{"sku": sku, "order": $order.id} )` does, and a path from that name gives `unknown` (types §2.4). `steps` alone is no source, and neither is a node, which is read at `output`, `successful`, `skipped`, `upstream_failed` or `error`: no read stops at either, not to take such a value whole, and not to step on from it by anything but the key that follows, so by no `*` or `**`, no index, no filter, no parenthesis and no call. So the sources that an expression reads are known from its text, and no text that it works out names a secret, an event or a node that is not before its reader. The check refuses each (§7).

A firing that failed is the one with an error. A firing that was cancelled has none, and `successful`, `skipped` and `upstream_failed` are each false of it.

Inside a map's region, the item is what the map emitted on its port. What a collect gathered is what the collect emitted, and so is the event of a trigger: each is a read of `steps.<id>.output`.

## 5. Triggers and the input

A run starts when an *event* is delivered to one of its workflow's triggers, and it starts from that trigger alone. The workflow's other triggers settle as skipped as the run starts, so the edges that leave them are not taken (foundations §2.2). A document has at least one trigger. What delivers an event is the trigger's kind to say: a start by the workflow's name, a call from another workflow, a request at a door. Where more than one trigger of a workflow takes a start by name, the start says which it means, by the trigger's id.

Every trigger's kind takes two fields under `with`, but for the trigger that takes a call, whose event is the run's input as it stands ([kinds](kinds.md) §7):

| Field | What it holds |
|---|---|
| `event_schema` | the schema of the trigger's event. Left out, the event is `unknown`, but for a trigger of a provider's kind, whose manifest states its event ([providers](providers.md) §2) |
| `input_mapping` | a value (§4) that reads `event`, and no other source, and gives the run's input. Left out, the event is the input |

The event is validated against `event_schema`, and the input against the document's `input_schema`, each as it enters (types §2.5). The check proves what it can before that: each read of an `input_mapping` fits the position of `input_schema` that it feeds. Where there is no mapping, there is no read to check, and the validation of the input is what holds.

A trigger emits once, on `main`, an exact object with two keys, each always there: `event`, the event as it was delivered, and `matched_at`, the instant at which the trigger took it. So a node reads a trigger's event as it reads any node, and a workflow whose triggers take events of different shapes states each shape in its trigger's `event_schema`.

## 6. The output

`output` is a value (§4): a literal, with an expression at any position that reads from the run. It is worked out once, when the run ends as `completed`, and it is the run's output. A run that ends in any other way has none. Left out, the output is an empty object.

What the output may read is the types page's to say (types §2.2): it reads the input, and nodes of the root region, and each read of a node may be missing, since a run completes whatever was skipped on the way. So an output whose tree may be missing is refused (types §2.3), as one read of a node always is: an output states its keys, and a key whose read gives no value is left out. The type of the output is part of the workflow's interface (types §2.7), so a caller's read of a key that the output does not state is refused where the two are deployed.

## 7. What the check refuses

Before any type is looked at, the check refuses a document in which:

1. an object holds a field that it does not take, or a field holds a value of a form that this page does not give it, or the file names a key twice, or nests deeper than a file may ([bounds](bounds.md) §1), or `kinegraph` is not `1`;
2. two nodes share an id, two message edges share an id, or two edges share their `from`, `port` and `to`;
3. an edge or a message edge names a node that the document does not hold, an edge leaves and enters one node, or the edges make a cycle;
4. an edge or a message edge leaves a port that its node does not have;
5. an edge enters a trigger or a receive, or a node that is neither has no in-edge;
6. there is no trigger;
7. an edge leaves the `error` port of a node that does not say `on_error: continue` (foundations §2.3), or a message edge leaves an `error` port, which is never active, so that the edge could never send (foundations §2.3, §2.5);
8. a message edge's `to` is not a call node;
9. `retry` or `timeout_seconds` stands on a node whose kind's work is not done in attempts, `retry` stands on a node of a mounted process, `join`, `when` or `on_error` stands on a receive, which has no firing (foundations §2.5), or `join` or `when` stands on a collect, whose firing neither decides (foundations §2.2);
10. an expression stands where none may, a slot holds what is not a path, a literal text is a path that opens with `$.` where an expression may stand, or the text of an expression, of a guard in CEL or of a predicate's pattern does not parse, or one of them, or a predicate, is past its bound (bounds §2);
11. a secret is read anywhere but as the whole of an expression in the configuration of an effect or a process, or a position that takes a secret alone holds anything but such a read, or a secret's name is not written as a space's name is (§4);
12. an expression makes a function, names one that it may not, writes `??` or `?:`, or uses `$toMillis` otherwise than as a call that writes one argument between its parentheses and stands nowhere in the right operand of a `~>`, or a guard in CEL calls a function that is not of CEL's standard definitions (§4);
13. `non_retryable_error_types` names an error type that no attempt of the node can fail with ([errors](errors.md) §5);
14. a trigger's `input_mapping` reads a source other than `event`, or `event` is read anywhere but there and in a trigger's `key` (§4, §5);
15. a read names no source: a path that stands inside no step of another starts at a key that is none; an expression takes the whole of what it is given, or may, by `$` or `$$` with no key of a source at once after it, by `*` or `**`, or by a call that stands there and takes it as its first argument (types §2.4) or is written otherwise than as the own name of one of JSONata's functions with its arguments; or a read stops at `steps` or at a node, or steps on from one by anything but the key that follows; or an expression writes `%` as a step (§4).

The foundations add what the check refuses of regions and of joins (§2.1, §2.2), and the types page what it refuses of schemas, of reads and of fit. The check reports every finding, in the form that types §3 states.

Two laws of the foundations are this page's to explain: a document that is written and read back is itself (L15), and a reference is legal exactly when it names an ancestor (L16).

## 8. Words

These add to the words of the foundations and of the types page.

| Word | Meaning |
|---|---|
| **digest** | the SHA-256 of a document's canonical form |
| **configuration** | what a node gives its kind, under `with` |
| **namespace** | the part of a kind's name before its first dot, which says whose kind it is |
| **event**, of a trigger | what is delivered to the trigger, and starts a run |
| **input** | what a run is given at its start |
| **output** | what a run that completed returns, as the document's `output` states it. In a path, `output` is the key of `steps.<id>.output`, which reads what that node emitted |
| **source** | where a path starts: the input, a node, the time, the run, its space, a secret, an event |
| **slot** | a path between `{{` and `}}` in a template. The value at the path is printed there |
| **subject** | the path that a predicate tests |
| **names**, of a document and a kind | a document names the kind of each of its nodes, and each kind that a node's configuration lists in the field that the node's kind's manifest marks with `node_kinds` (§2) |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| binding, bindable | a read; a field that takes an expression |
| condition, of a node or an edge | guard, which is written `when` |
| source node | trigger |

## Why

**Why one file, and JSON.** A workflow is read by more programs than write it: the check, the machine, a rehearsal, a screen that draws it, and an agent that is asked to change it. Each reads the same file with no code of the author's to run first. A graph that a program builds can only be known by running the program.

**Why nodes are a list.** The order in which a step's commands come is part of what two runners must agree on, and it follows the order of the nodes. A list states that order in the document, where a change to it is seen.

**Why a kind's fields stand under `with`.** With the two side by side, every new field of the format could take a name that some kind already uses. Apart, the format and the kinds each grow without asking the other.

**Why an edge has no id and a message edge has one.** Nothing speaks of one edge: a join reads the states of its in-edges, and two edges between the same port and node would be the same edge. A message edge is spoken of each time it sends, by the receipt of its message.

**Why an expression is always an object.** A text that is sometimes a path makes every text a question, for the author and for the check. With `$expr`, a text is a text, and what reads a value says so.

**Why a path is JSONata's.** An expression is JSONata, and a path alone is the simplest expression. A second way of writing paths, for slots and for subjects, would be a second rule for which keys need quoting and how an index is written. The price is the backticks around a node's id with a hyphen in it.

**Why an expression makes no function and reads no clock.** A function that an expression makes can call itself, and then nothing says that the expression ends. None is made in any form, so that the rule has no edge to argue over. A clock or a draw at random gives one value when a step runs and another when the run is read again, and the two would not be one run (foundations, L1 and L2). A text that is evaluated is an expression that the check never read.

**Why `??` and `?:` are refused.** JSONata's grammar takes everything to the right of either as its right side, and binds each more tightly than `and` and `or`. The library that reads an expression here groups them otherwise, so `a ?? b ?: c` and `a or b ?? c` would each give another value than JSONata gives. A text that means one thing here and another in every other JSONata is worse than one that is refused, and admitting the two later takes nothing back. They are admitted once the two readings are one.

**Why a guard is always `when`.** A guard means the same wherever it stands, so it is written the same.

**Why the canonical form is of the document as written.** Filling in what is left out would need each kind's manifest, and then one file would have a different digest beside each version of a kind. Rewriting a schema into another draft would tie the digest to how the check reads schemas. As written, a document's digest depends on the document alone.

**Why there is no field that nothing reads.** A field that the engine carries and never reads is a promise with no one to keep it: its meaning is whatever each reader takes it to be. A fact about a workflow that the engine does not need belongs where it is used.

**Why an output that is left out is an empty object.** A workflow that returns nothing still returns the same thing in every run, and a caller that reads a key of it is refused by the check, not surprised by a run.
