# The manifest

What a kind states of itself, as a file that the check reads without the kind's code. This page builds on the [foundations](foundations.md), on [types](types.md) and on [the document](document.md), and uses their words. The types page says what a manifest is for, and when a version of a kind keeps its promise (types §2.7). This page says how a manifest is written, what each part of it tells the check, and how a manifest travels from a kind's code to a run.

## 1. The manifest

A kind has one *manifest* for each of its versions, but for the thirteen of kinegraph's own that have none (below). A manifest is a JSON object with these fields:

| Field | What it holds | |
|---|---|---|
| `manifest` | the version of this format, which is `1` | required |
| `kind` | the kind's name, as a document writes it before the `@` (document §2) | required |
| `version` | the kind's version, as a document writes it after the `@` | required |
| `shape` | how the kind's work is done: `effect` or `process`. A provider's event has a third, `trigger`, whose manifest the [providers](providers.md) page states (§2) | required |
| `description` | what a node of the kind does, for whoever chooses it | required |
| `config` | the schema of a node's configuration: what `with` takes (§2) | required |
| `ports` | the kind's ports, by name (§3) | an effect and a process, required |
| `node_ports` | the ports that each node of the kind states for itself (§3) | a process alone |
| `node_kinds` | the kinds that each node of the kind names, whose jobs its turns may ask for (§3) | a process that takes turns |
| `messages` | the messages that a process takes, by name (§3) | a process alone |
| `state` | the schema of what a process keeps between its turns (§3) | a process that takes turns, required |
| `runner` | the runner whose program the work of a mounted process is: `temporal` (below) | a mounted process alone |
| `failures` | the failures of the kind's own code, by error type ([errors](errors.md) §4) | an effect and a process |
| `retry`, `timeout_seconds` | what a node of the kind takes where it leaves them out (document §2) | |
| `connection` | whether a node of the kind names a connection: `required` or `optional`. Left out, it names none ([providers](providers.md) §3) | |
| `examples` | what the kind gives for what it is given (§4) | at least one, in a manifest that a library makes from a kind's code. The library asks the kind's author for it, and the check asks for none (§4) |

```json
{
  "manifest": 1,
  "kind": "shop.refund",
  "version": "1",
  "shape": "effect",
  "description": "Refund an order at the shop's payment desk.",
  "config": {
    "type": "object",
    "properties": {
      "order_id": {"type": "string", "x-takes": "expression"},
      "cents": {"type": "integer", "minimum": 1, "x-takes": "expression"},
      "note": {"type": "string", "x-takes": "template"}
    },
    "required": ["order_id", "cents"],
    "additionalProperties": false
  },
  "ports": {
    "main": {
      "schema": {"type": "object", "properties": {"refund_id": {"type": "string"}}, "required": ["refund_id"]}
    }
  },
  "failures": {
    "shop.busy": {"description": "The payment desk is closed, and opens again."}
  },
  "retry": {"attempts": 3},
  "examples": [
    {"with": {"order_id": "o1", "cents": 500}, "port": "main", "output": {"refund_id": "r1"}}
  ]
}
```

**A kind has one of two shapes.** An *effect* does its work in attempts and settles once. A *process* stays open and waits for what happens to it (foundations §2.1). One that takes turns takes each thing in one turn, and a turn is done in attempts as an effect's work is, so `retry` and `timeout_seconds` are of an effect's work and of each turn of a process. The machine knows a node of a kind that has a manifest by its shape and never by its kind's name, so a new kind asks nothing of the engine.

**A process's work is done in turns, or it is *mounted*.** A manifest that names a `runner` says that the kind's work is a program of that runner's own, such as one that was written for it before the kind was. The runner starts one for each firing, and it runs for as long as the firing is open. It takes no turn. It emits as it goes, each emission with an id that it gives, and it is handed each message of its own when the message is admitted ([machine](machine.md) §5.4, §5.8). It keeps what it must remember itself, so its manifest holds no `state`. Its work is one job that is tried once, so neither its manifest nor a node of it states `retry`. A job has a deadline, and work that may take days must not take the 60 seconds that a node has where nothing is said (document §2), so the manifest states `timeout_seconds`. A node of the kind may state `timeout_seconds` too, which holds for it in place of its manifest's. The deadline stays even so: it is how the runner learns of a program that was ended by force and says nothing ([Temporal runner](temporal.md) §6). One runner mounts work, `temporal` ([Temporal runner](temporal.md) §6). Under another, an attempt at the work fails at once ([worker](worker.md) §4). A rehearsal answers for a mounted process as for any process, from its examples or from what its scenario says (§4).

**A kind that is not kinegraph's own has a namespace** (document §2). Of kinegraph's own kinds, the [pack](pack.md)'s three and `agent` have manifests too, which the check carries with it. The twelve that the [kinds](kinds.md) page states, and `on_webhook`, have none: the check and the machine carry each as its page states it (kinds §1, [starts](starts.md) §4). What another page says of a kind's manifest, it says of that page for such a kind.

**Every field is one that something reads,** as in a document: the check refuses a field that this page does not name. `contracts/schemas/manifest.v1.json` states this page's fields and the form of each, as JSON Schema ([document](document.md) §1).

## 2. The configuration

`config` is the schema of an exact object, so a node that writes a field which its kind does not take is refused. Each of its positions says, with the keyword `x-takes`, what form of value a node may write there:

| `x-takes` | A node may write |
|---|---|
| left out | a literal. The value is the same in every run, and the check can read it |
| `expression` | a literal or an expression (document §4) |
| `template` | a literal, a template or an expression. A template gives text, so text fits the position |
| `secret` | the read of a secret, alone (document §4), and nothing else |

The keyword covers its position and every position inside it. A position inside may carry the keyword again, where §7 lets it stand, and what it says holds there. In any other schema of a manifest the keyword says nothing. The schema at a position that takes an expression says what the value must be once the node's reads are resolved. The check proves that each read fits it (types §2.3), and the engine validates the whole configuration against `config` before any work is asked for (types §2.5).

**A position that takes a secret alone** is filled by a document's author alone. The turn of a process gives none in an asked job's `with` (machine §5.11), and an agent's model is not shown one ([agent](agent.md) §2). What a kind's code owes of a secret's value that it is given is said on the [worker](worker.md) page (§2).

## 3. Ports, messages and state

`ports` gives each port a name, written as a node's id is, and an object with these fields:

| Field | What it holds | |
|---|---|---|
| `schema` | the schema of what the port emits | required |
| `closes` | `true`, where an emission on the port is its firing's closing emission | a process's port alone |
| `cap` | the most emissions that one firing makes on the port, an integer from 1 to 4,294,967,295. Left out, the port emits once | a process's port that does not close |

**An effect states one port, `main`.** It has a second, `error`, as every node that settles once does: nothing is emitted on it, and an effect that fails fails as a firing, whose error has the type of an error (foundations §2.3, errors §1). **A process states each port that it emits on, but for those that it leaves to its nodes (below), and at least one that closes.** An emission on a port that closes ends the firing (foundations §2.1), so such a port emits once. Its shape gives it one more port that closes, `failed`, on which it closes where its work fails (foundations §2.3), emitting an error (errors §1). A manifest states no port named `error` or `failed`, with the case of letters ignored.

**A kind states its own failures.** `failures` gives each error type that the kind's code fails with a `description` and, where such an error holds any, the schema of its `details` ([errors](errors.md) §4). A process states there the errors that it closes on `failed` with, too.

**A position that the node states.** A manifest may leave a position of a port's schema to each node, with the keyword `x-stated-by` and the name of a field of `config`. The position holds that keyword and no other:

```json
{"schema": {"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}, "required": ["data"]}}
```

That field is an object in `config` and takes no expression. On each node it holds a schema, which the check reads, and refuses where it is not one. The schema states the type of the position, and the engine validates what the port emits against it (types §2.2). Where the node leaves the field out, the position is `unknown`.

**Ports that the node states.** A process's manifest may leave further ports to each node, with the field `node_ports`. It is an object with two fields, both required: `stated_by`, the name of a field of `config`, and `schema`, the schema of what each such port emits.

```json
{
  "node_ports": {
    "stated_by": "outcomes",
    "schema": {"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}, "required": ["data"]}
  }
}
```

That field of `config` is a list of objects and takes no expression. The schema of its items requires `name`, a text, and declares `cap`, an integer, beside whatever else the kind gives an item. On each node, each item of the list states one port. The item's `name` is the port's name, written as a node's id is. Its `cap` is the most emissions that one firing makes on the port, and is 500 where the item leaves it out (foundations §2.6), whatever the items' schema says of a default. A bound that the schema gives `cap` holds as any refinement of `config` does. Such a port does not close. Inside `node_ports`, `x-stated-by` names a field of the item and not of `config`, so each item states the position for its own port:

```json
{
  "id": "sort",
  "kind": "shop.sort_return@1",
  "with": {
    "outcomes": [
      {"name": "restock"},
      {"name": "repair", "cap": 1, "data_schema": {"type": "object", "properties": {"fault": {"type": "string"}}, "required": ["fault"]}}
    ]
  }
}
```

This node has its kind's own ports and two more. `restock` emits up to 500 times, and its `data` is `unknown`. `repair` emits once, and its `data` is an object with a `fault`.

On one node no two ports share a name, with the case of letters ignored. The check refuses a node whose item takes the name of another item, of a port that the manifest states, or of `error` or `failed`, and an item whose `cap` is below 1. A node that leaves the list out, or writes it empty, has its kind's own ports alone. A choice and a call, which are kinegraph's own, name their ports on the node by rules of their own ([kinds](kinds.md)). Inside a region, a node may state only ports whose `cap` is 1, as the foundations say of every node there (§2.1).

**Kinds that the node names.** A process that takes turns may leave to each node the kinds whose jobs its turns ask for (machine §5.11), with the field `node_kinds`. It is an object with one field, required: `stated_by`, the name of a field of `config`.

That field of `config` is a list of objects. The schema of its items requires `kind`, a text, and declares `with`, an object, and `connection`, a text, beside whatever else the kind gives an item. The field takes no expression, and no position inside it carries `x-takes`. On each node, each item names one kind and its version, written as a node's `kind` is, and the document names that kind (document §2). The item's `with` holds fields of that kind's configuration, and each position in it takes what that kind's `config` says of it (§2). Every other position of the item takes a literal. The item's `connection` is the one that a job of that kind acts under (providers §3).

```json
{
  "manifest": 1,
  "kind": "shop.settle_return",
  "version": "1",
  "shape": "process",
  "description": "Settle a return by the remedy that the desk chooses, among those that the node names.",
  "config": {
    "type": "object",
    "properties": {
      "remedies": {
        "type": "array",
        "items": {
          "type": "object",
          "properties": {"kind": {"type": "string"}, "with": {"type": "object"}, "connection": {"type": "string"}},
          "required": ["kind"]
        }
      }
    },
    "required": ["remedies"],
    "additionalProperties": false
  },
  "node_kinds": {"stated_by": "remedies"},
  "ports": {
    "settled": {"closes": true, "schema": {"type": "object", "properties": {"remedy": {"type": "string"}}, "required": ["remedy"]}}
  },
  "messages": {
    "choose": {"type": "object", "properties": {"remedy": {"type": "string"}, "cents": {"type": "integer"}}, "required": ["remedy"], "additionalProperties": false}
  },
  "state": {"type": "object"},
  "examples": [
    {"with": {"remedies": [{"kind": "shop.refund@1"}]}, "port": "settled", "output": {"remedy": "shop.refund@1"}}
  ]
}
```

A node of this kind names two kinds:

```json
{
  "id": "settle",
  "kind": "shop.settle_return@1",
  "with": {
    "remedies": [
      {"kind": "shop.refund@1", "with": {"order_id": {"$expr": "input.order_id"}}},
      {"kind": "webhook@1", "with": {"url": "https://repairs.example.com/requests"}}
    ]
  }
}
```

The node gives a refund its order, as an expression, since `order_id` takes one in the refund's `config` (§1), and the turn that takes the message `choose` gives it the `cents`.

The check refuses a node whose item names a kind that is not an effect, or the kind and version of another item; whose item's `with` states a field that its kind's `config` does not take, or a value that does not fit it (types §2.3); whose item names a connection where its kind takes none, or none where its kind requires one (providers §3); and whose item's `with` leaves out a position that its kind requires and that takes a secret alone (§2). A node that leaves the list out, or writes it empty, names no kind there.

**A process says two things more.** `messages` gives each message of its own that it takes a name, written as a node's id is, and a schema. `state`, of a process that takes turns, is the schema of what the engine keeps for it between its turns. The engine validates each as it enters (types §2.5):

```json
{
  "manifest": 1,
  "kind": "shop.pick",
  "version": "1",
  "shape": "process",
  "description": "Wait for a packer to pick an order, for three days at most.",
  "config": {
    "type": "object",
    "properties": {"order_id": {"type": "string", "x-takes": "expression"}},
    "required": ["order_id"],
    "additionalProperties": false
  },
  "ports": {
    "picked": {"closes": true, "schema": {"type": "object", "properties": {"by": {"type": "string"}}, "required": ["by"]}},
    "expired": {"closes": true, "schema": {"type": "object"}}
  },
  "messages": {
    "pick": {"type": "object", "properties": {"by": {"type": "string"}}, "required": ["by"], "additionalProperties": false}
  },
  "state": {"type": "object", "properties": {"order_id": {"type": "string"}}, "required": ["order_id"]},
  "examples": [
    {"with": {"order_id": "o1"}, "port": "picked", "output": {"by": "ana"}}
  ]
}
```

## 4. Examples

A manifest holds *examples*. Each is an object with a configuration under `with`, the name of a port under `port`, and what that port gave under `output`. A manifest that a library makes from a kind's code holds at least one, which the library asks of the kind's author. One that comes from an outside system's catalogue may hold none ([providers](providers.md) §7). The library alone holds the rule: the check cannot tell where a manifest came from, and refuses none for holding no example (§7). The port is one of the kind's own, or one that the example's own `with` states (§3). The configuration is one whose reads are resolved, so it holds no expression.

The check validates each example against the manifest that holds it: `with` against `config`, and `output` against the schema of the port. An example is how a reader learns what the kind gives before running it, and a rehearsal, which does none of the kind's work, answers for the kind from the first, where its scenario says nothing ([scenario](scenario.md) §2).

## 5. From the code to a run

**A manifest is worked out, never written by hand.** The library that a kind's code is written with makes it from the code: the types of what the code takes and gives become the schemas. The engine does not see the text of a secret (document §4), so it holds a configuration to every keyword of the schema of `config` but those whose truth turns on that text, at the secret's position or above it. There the kind's type alone can refuse, where the work runs (worker §2). So whatever the schema states that turns on a secret's text is the author's to have the type hold, as a version's promise is the author's to keep, and what the type does not hold of it is held by nothing. The type may hold more than a schema can state: a configuration that it refuses for such a rule fails the attempt with `given.violated`, and a version keeps such a rule as it keeps a refinement (§6).

**A project keeps its manifests in one file, the *lock file*,** `kinds.lock.json`, in its repository beside its documents. It is a JSON object with two fields: `lock`, the version of the file's format, which is `1`, and `kinds`, a list that holds one manifest, as a JSON object, for each kind and version. Whoever writes the file sorts the list by kind and then by version, each compared as text, so that the file changes only where a kind does. The order binds its writer alone: the check takes the list in whatever order it stands. `contracts/schemas/lock.v1.json` states the file's form. The check reads a document beside the lock file that stands in the document's own folder, and beside none where that folder holds none, so it needs neither the code nor a server.

**A worker's program gives its manifests when asked.** Started with `--manifests` as its last argument, it writes one line to standard output, ended by a line feed: a lock file of the kinds whose manifests its library makes from their code. It writes nothing else there, needs nothing of what a worker is told (worker §5), takes no job, asks no server, and ends with status 0. Where one of those manifests cannot be worked out, or two of them are of one kind and version, it writes nothing to standard output, says why on standard error, and ends with another status. A project's lock file takes its own kinds' manifests from what its workers' programs give so: `kinds lock` writes it ([project](project.md) §4). A provider's kinds reach it from the catalogue ([providers](providers.md) §1).

**A manifest's *digest* is the SHA-256 of its canonical form** (document §1). Like a document's, the form is of the manifest as it was worked out: no schema in it is rewritten.

**A deployment carries the manifests of the kinds that its documents name and that are not kinegraph's own.** A revision of a workflow is its document together with those manifests, each by its digest. A run keeps its revision, and so the manifests that it started with. A change to a manifest alone makes a new revision of each workflow that names the kind. No worker is refused for the build that it runs (worker §1). So it is for whoever deploys to deploy a revision only once no worker that carries one of its kinds still runs a build whose manifest of that kind is older than the one that the revision holds.

So a manifest has one home, the repository, and a change to it is seen where a change to the code is seen. No server keeps a list of kinds.

## 6. What a version keeps

A version is a promise, and the types page says when its types keep it: what the kind takes may only grow, what it gives still fits what it promised, and a process still reads what it saved (types §2.7). A version also keeps these, which are not types:

- its shape, and whether it is mounted;
- whether it takes a connection: a kind that takes one goes on taking it, and one that does not require one does not come to ([providers](providers.md) §3);
- its ports: none is added and none is taken away, and each keeps whether it closes and its cap;
- its messages: none is taken away. A new one is growth in what the kind takes;
- its `failures`: no error type is added and none is taken away, and the schema of each one's `details` is kept as the type of a port is (types §2.7). One taken away would make wrong a node that names it among its `non_retryable_error_types`, and one added is an error that no document was checked against;
- what each position of `config` takes: each `x-takes` stays as it is. A wider one would read text that a document already holds in another way, as where `{{` becomes a slot;
- each `x-stated-by`;
- its `node_ports`: it is neither added nor taken away, and `stated_by` stays as it is. Its `schema` is the type of a port, and is kept as one (types §2.7);
- its `node_kinds`: it is neither added nor taken away, and `stated_by` stays as it is;
- what the schemas of what it takes say beyond a type, in `config`, in each message and in `state`: a refinement, and any other keyword that can refuse a value (types §2.1). None is added and none is changed, though one may be taken away. Fit does not see these (types §2.3), and a narrower one would refuse a value that a document already writes or that a process already saved. A rule that the type of `config` holds and no schema states (§5) is kept in the same way: none is added and none is changed, though one may be taken away. No manifest shows such a rule, so no check can say that it changed.

A change to any of these owes a new version. The description, each failure's `description`, the examples, and what `retry` and `timeout_seconds` are where a node leaves them out may change under one version. No document that was right becomes wrong by them, though a node that left one out follows the new number.

## 7. What the check refuses

The check refuses a manifest in which:

1. an object holds a field that it does not take, or a field holds a value of a form that this page does not give it, or `manifest` is not `1`;
2. `kind` or `version` is not written as a document writes one, or a kind that is not kinegraph's own has no namespace;
3. `config` is not the schema of an exact object;
4. in `config`, `x-takes` holds another value, or says `template` or `secret` at a position that text does not fit, or stands anywhere but at the root and at the positions that `properties`, `additionalProperties` with no `patternProperties` beside it and the keywords of a list's items give from there, so not in a definition, nor beneath an `anyOf`; or stands, in Draft 7, beside a `$ref` or beneath a keyword beside one;
5. `x-stated-by` names a field that is not declared where it is looked for, in `config`, or among an item's fields inside `node_ports`; or the field is not an object there, or takes an expression; or another keyword stands beside it in its position;
6. an effect holds `node_ports`; or `stated_by` names a field that `config` does not declare, that is not there a list of objects whose schema requires `name`, a text, and declares `cap`, an integer, or that takes an expression;
7. an effect, or a process that names a runner, holds `node_kinds`; or its `stated_by` names a field that `config` does not declare, that is not there a list of objects whose schema requires `kind`, a text, and declares `with`, an object, and `connection`, a text, or that takes an expression or holds a position that carries `x-takes`;
8. an effect states a port other than `main`, or gives it `closes` or `cap`; a process states no port that closes, or gives a `cap` to one that does; or a port is named `error` or `failed`, or two ports, or two messages, share a name, with the case of letters ignored in each;
9. an effect holds `messages`, `state` or `runner`; a process that names no runner holds no `state`; a process names a runner other than `temporal`; or a process that names one holds `state` or `retry`, or states no `timeout_seconds`;
10. an example names a port that neither the kind nor the example's own `with` states, or does not pass the schema that it is held to;
11. `failures` names an error type that is not written as one is, that does not open with the namespace of a kind that has one, or that the engine makes ([errors](errors.md) §2, §3); or gives one a `details` that is not the schema of an object;
12. `retry` names, among its `non_retryable_error_types`, an error type that no attempt of the kind can fail with (errors §5).

It refuses a lock file that holds two manifests of one kind and version. A document that names a kind which the lock file does not hold is refused as the document page says (document §2).

## 8. Words

These add to the words of the three pages that this one builds on.

| Word | Meaning |
|---|---|
| **shape** | how a kind's work is done, which is all that the machine knows of a kind |
| **effect** | a kind whose work is done in attempts and settles once |
| **mounted**, of a process | its work is one program of a runner's own, started for each firing, which takes no turn |
| **example** | a configuration, a port and what the port gave, held in a manifest |
| **lock file** | the file in which a project keeps the manifests of its kinds |
| **revision** | a workflow's document together with the manifests of the kinds that it names and that are not kinegraph's own, as one deployment made them live |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| registry | the lock file. No server keeps a list of kinds |
| contract, of a kind | manifest |
| step type | kind |

## Why

**Why a kind states itself in a file.** The check, a rehearsal and a screen each need to know what a node takes and gives, and none of them should have to start the kind's code to learn it. A file can be read offline, in any language, and compared with the file before it.

**Why the manifest marks what takes an expression.** A field that is the same in every run is one that the check can read: a schema that states a type, a name that the graph depends on. The mark tells the check which fields those are, and tells an author where a read may stand.

**Why the configuration is exact.** A field that a kind does not take is a mistake in the document, most often a misspelt name. An exact object lets the check say so, where a loose one would carry the field to the code and lose it there.

**Why an effect states `main` alone.** Every effect fails in one way: its firing fails, with an error that is told apart by its error type (errors §5), and an edge on its other port, `error`, reads that failure. A port that each manifest wrote out again could differ from one kind to the next, and every reader of an error would have to ask which kind it came from.

**Why a port says whether it closes.** Whether an emission ends a firing is a fact about the port, and the same for every node of the kind. Stated once in the manifest, it is there for an author to read before any run, and the kind's code has no second way to say it.

**Why a kind may leave ports to its nodes.** Some work ends in outcomes that only a node's author can name: a kind that sorts what it is given, or one in which a person or a model chooses among answers. A manifest that listed the names would be a kind for each list. Stated on the node, each outcome is a port that an edge leaves, with a cap and a type that the check reads before any run. An effect has no need of them: it settles once, and a switch after it chooses among what it gave.

**Why the kinds whose jobs a process asks for are named on its node.** A process that could ask for a job of any kind would ask for one that no check had seen: its manifest might be in no revision, and what the node gives it could not be checked before a run. Named on the node, each is a kind that the document names, so the check holds the node's item to its manifest, and a deployment carries that manifest with the document.

**Why a library asks for an example.** A schema says what a value may be, and an example shows one. An author who has never run the kind reads the example first, and a rehearsal needs an answer to give for the kind's work. The check holds the example to the schemas, so it cannot go stale.

**Why the lock file is in the repository.** A manifest that lived on a server would be a second home for what the code already says, and the two would drift. In the repository, a change to a kind arrives in the same pull request as the change to its code, and is reviewed with it.

**Why the digest is of the manifest as worked out.** Two libraries may write one kind's schemas in two ways. Rewriting each schema into one form before the digest is taken would make the digest depend on the rewriting. The promise of a version is judged by fit, which compares types, so nothing needs two manifests of one kind to be the same bytes.

**Why a version keeps its ports.** A document is written against the ports that it saw. A port that appears later is one on which a process may close with no edge to follow it, and the document's author never chose that.

**Why a process may be mounted.** Work that already runs as a program of a runner's own, with its own state and its own waits, would have to be written again to take turns. Mounted, it joins a graph as it is. Its manifest states its ports and its messages as any process's does, so the check, a rehearsal and a run's record read it as they read any process. What it gives up is every other runner.

**Why mounted work is tried once.** A turn that fails has given nothing, so it can be given the same state and the same event again. Mounted work emits as it goes, and what it emitted has already fired what follows it. A second attempt would begin again under a graph that has moved on. What keeps such a program going through a fault is its own runner.
