# Providers

How a workflow acts at an outside system, and how it starts from what happens there. A *provider* is code whose kinds an outside system's catalogue defines, which serves that system and runs outside the server ([graphs](graphs.md)): the system's actions are effects, and its events are triggers. Whoever runs kinegraph runs the provider. This page says what a provider is asked and what it may ask: the manifest of an event's kind, the connection that a node names, the work that a worker takes by namespace, the upkeep of subscriptions, and the delivery that a provider hands in. It builds on [the document](document.md), [the manifest](manifest.md), [the worker protocol](worker.md), [starts](starts.md) and [deployments](deployments.md), and uses their words and those of [intake](intake.md) and [access](access.md).

## 1. A provider and its kinds

A provider is known by a namespace (document §2), and every kind of that namespace is its own. kinegraph names no outside system. `tickets`, in this page's examples, is one that an adopter serves.

**A kind keeps the outside system's own name.** After the namespace, a kind's name is the system's name for the action or the event, and its version is the system's label for a version, each as the system writes it: `tickets.add_comment@3`. Where a system has no versions, its provider gives a label that changes whenever the manifest does.

**A kind and version, one manifest.** A provider answers the same manifest for a kind and version whenever it is asked. A changed contract is then a changed name, which a document must take up to follow.

**An action is an effect.** Its manifest is one as an author's own kind has (manifest §1), its work is done in attempts by a worker, and its firing emits on `main`, or fails as that of any node that settles once does (foundations §2.3). The machine, a runner and a rehearsal learn nothing new from it.

**An event is a trigger,** and its kind has a manifest of a third shape (§2).

**A provider's manifests come from the outside system's catalogue,** where an author's come from code. They stand in the lock file as any manifest does, a deployment carries them, and a revision keeps them (manifest §5). So the check reads a provider's kinds beside the document and asks no provider, and a change to one is seen where a change to the code is seen.

What a provider does is four things, and each has its own road:

| It | When | Stated in |
|---|---|---|
| answers a kind's manifest from the catalogue | when a project takes the kind into its lock file | §2, manifest §1 |
| does an action | when it is handed a job of the kind | §3, §4 |
| sets a subscription at the outside system, or stops one | at the upkeep that follows each deployment | §5 |
| takes the outside system's request, proves it, and hands in the events that it holds | when the system sends one | §6 |

A library for writing a provider gives its author these as five functions: `describe`, `act`, `ensure`, `remove` and `receive`. A provider of actions alone has the first two.

The server runs no provider, takes no request of an outside system for a provider, and keeps no credential of an outside system (§3).

## 2. The manifest of an event's kind

A kind that is not kinegraph's own may have a third shape, `trigger`. Its manifest holds these fields and no other:

| Field | What it holds | |
|---|---|---|
| `manifest`, `kind`, `version`, `description` | as in every manifest (manifest §1) | required |
| `shape` | `trigger` | required |
| `config` | the schema of what a node writes under `with` to say which events it wants | required |
| `event` | the schema of the event | required |
| `connection` | whether a node names a connection (§3) | |

```json
{
  "manifest": 1,
  "kind": "tickets.ticket_opened",
  "version": "3",
  "shape": "trigger",
  "description": "A ticket was opened in a queue.",
  "connection": "required",
  "config": {
    "type": "object",
    "properties": {"queue": {"type": "string"}},
    "required": ["queue"],
    "additionalProperties": false
  },
  "event": {
    "type": "object",
    "properties": {"ticket": {"type": "string"}, "subject": {"type": "string"}},
    "required": ["ticket"]
  }
}
```

A trigger has the one port `main`, on which it emits its event as every trigger does (document §5), so its manifest states no port. Nothing of a trigger is tried in attempts, so it states neither `retry` nor `timeout_seconds`. It holds no example: a rehearsal says itself what arrives (§7).

**A node of such a kind** is a trigger of its document, and it reads as any other:

```json
{"id": "opened", "kind": "tickets.ticket_opened@3", "connection": "support-desk",
 "with": {"queue": "billing"}},
{"id": "reply", "kind": "tickets.add_comment@3", "connection": "support-desk",
 "with": {"ticket": {"$expr": "steps.opened.output.event.ticket"}, "text": "We are on it."}}
```

Under `with` it takes the fields that `config` declares, and three more: `event_schema` and `input_mapping`, which every trigger takes (document §5), and `key`, which reads `event` and gives the start's key as an `on_webhook`'s does (starts §4.1). The manifest's `event` is the schema of its event, so a node most often leaves `event_schema` out. One that states it narrows the event: the check holds `event_schema` to fit `event` (types §2.3) and reads the event at the type that the node states, and an event is held to both as it enters. Where the outside system states no schema, `event` admits anything, and the event is `unknown` until a node states its schema.

A version of an event's kind keeps what any version keeps (manifest §6): what a node writes may only grow, and the event still fits what the version promised.

**What `config` declares is written as literals.** No position of it takes an expression or a template, and none reads a secret. A trigger is set up before any run exists, so there is nothing to read, and its configuration is what names its subscription (§5).

## 3. A connection

A *connection* is the name of an account at an outside system (access). A node names the one that it acts under, or listens on, in a field of its own beside `with`:

| Field | What it holds | |
|---|---|---|
| `connection` | the connection's name: a text of 1 to 128 characters, written as a literal and compared exactly as written | where the kind's manifest takes one |

A manifest of any shape may hold `connection`, which is `required` or `optional`. Left out, a node of the kind names none. The check holds a node to it: a connection where the kind takes one, and one where the kind requires it. A node's item for a kind that it names in a field marked with `node_kinds` (manifest §3) names a connection in the same way, for the jobs of that kind that its process asks for, and the check holds the item to that kind's manifest.

**kinegraph keeps the name and nothing more.** It holds no credential of an outside system, runs no sign-in and has no list of accounts. The provider resolves the name where its work runs, for the space that the work is of.

A job carries its node's connection in a field of its own, `connection`, beside `given`, and leaves the field out where the node names none. An asked job carries its item's in the same way (machine §5.11). Where a connection is optional and none is named, the provider chooses one for the space. Where the provider knows no connection of the name, the attempt fails with the error `connection.not_found` ([errors](errors.md) §3.1), and no further attempt is made.

## 4. Work by namespace

A catalogue may hold thousands of kinds, and its provider's worker carries them all. So in `take` (worker §3) a worker may say a namespace where it would say a kind and a version. It is then handed jobs of every kind of that namespace, at every version, in its space, and the upkeep of that namespace (§5). A worker may say kinds and namespaces together, and a namespace is registered no more than a kind is (worker §1).

A job that such a worker is handed for a node is the job that any worker is handed (worker §2): the kind and version say which action, `given` holds the node's configuration, and `connection` the account. Every attempt carries the job's key, and the provider passes it on where the outside system takes one, so that an action which is sent twice is done once.

## 5. Subscriptions and their upkeep

A *subscription* is what a provider sets at an outside system so that the system sends a trigger's events (intake). intake keeps one registration for each live trigger of a provider's kind, as it keeps one for each `on_webhook` (starts §4.4), and each such registration wants a subscription.

**A subscription is named by its key:** the text `sha256:` and then, in lower-case hexadecimal, the SHA-256 of the canonical form (document §1) of an object with four fields. `space` holds the space's name. `kind` holds the kind and its version as the node writes them. `connection` holds the node's connection, and null where it names none. `config` holds what the node writes under `with`, without `event_schema`, `input_mapping` and `key`: those say what the node makes of an event, and nothing of which events it wants. Two live triggers of a space whose keys of a subscription are equal want one subscription, and it is wanted for as long as one of them is live.

A subscription is in one of four states:

| State | Means |
|---|---|
| `pending` | it is wanted, and no upkeep has answered for it since it came to be wanted |
| `listening` | its provider answered with the *id* that the outside system, or the provider, knows it by |
| `failed` | the last upkeep did not make it, with the error |
| `removing` | it is no longer wanted, it has an id, and its provider has not yet said that it is gone |

A subscription keeps its id from the first result that gives one until its provider answers that it is gone, whatever its state becomes meanwhile. One that is no longer wanted and has no id is forgotten at once. One that is wanted again while it is `removing` is `pending`, and keeps its id.

**Upkeep follows every deployment.** After each deployment of a space that is made, the one that changed nothing too (deployments §5), intake asks runs for one job of each namespace that has a subscription in the space. The job states the whole of what is wanted, not what changed:

```json
{"deployment": 41,
 "wanted": [{"key": "sha256:…", "kind": "tickets.ticket_opened", "version": "3",
             "connection": "support-desk", "config": {"queue": "billing"}}],
 "unwanted": [{"key": "sha256:…", "id": "sub_81"}]}
```

This object is the job's `given`. `deployment` is the deployment's number (deployments §7). `wanted` holds every subscription of the namespace that a live trigger wants. `unwanted` holds every one that is `removing`. The job has no kind, run, node or tag of its own: it names its `namespace` in their stead, and only a worker that said that namespace takes it (§4).

**The job is tried as a firing's work is.** runs tries it in attempts by the worker protocol's rules (worker §4), with the retry and the timeout that a node has where it and its kind say nothing (document §2), and makes another attempt by the rule that a firing's work has (machine §5.3). Then it tells intake how the job ended: with a result, or with its last attempt's failure. The job's key is written as the machine writes one (machine §4), from four parts: the word `upkeep`, the space's name, the namespace and the deployment's number. So it is the same at every attempt and is no other upkeep's. Its result holds two lists:

| Field | Holds, for each |
|---|---|
| `subscribed` | wanted key of a subscription: the `key`, and either the subscription's `id`, a text, or an `error` ([errors](errors.md) §3.4) |
| `removed` | unwanted subscription: its `id`, and an `error` where it could not be removed |

A result that does not hold the two lists in this form does not pass, and its attempt is a failed one, as any attempt is whose result does not pass (worker §3). The failure that the provider's worker settles an attempt at the job with, and each `error` of its result, are held as [errors](errors.md) §3.4 says.

**A result is applied to a subscription as it then is,** which a deployment may have changed since the job was asked. When the job settles with a result:

- A key of a subscription that the job asked for, and that is still wanted, is `listening` under the `id` that was answered for it, or `failed` with its `error`. One that the result does not name is `failed`, and its error is `subscription.no_result` ([errors](errors.md) §3.4).
- An `id` that is answered for a key of a subscription that is no longer wanted is kept, and its subscription is `removing`, so that the next upkeep asks for its removal.
- A subscription whose removal is answered without an error is forgotten. Where it is wanted again, it loses its id and stays `pending`, and the next upkeep asks for it anew.
- Any other removal that the job asked for changes nothing: its subscription stays as it is. What a result names that the job did not ask is ignored.

When the job's last attempt fails, each key of a subscription that the job asked for, and that is still wanted, is `failed` with that attempt's error, and nothing else changes. A subscription that came to be wanted after the job was asked stays `pending` either way. Each subscription says the number of the deployment whose upkeep last settled it, so a reader can tell a result for its own deployment from one for an earlier one.

**One upkeep of a namespace is in flight in a space at a time.** Where a deployment is made while one is in flight, its own is asked when that one ends, and states what is wanted and unwanted then. Where several were made meanwhile, the newest alone is asked: each states the whole.

**What a provider promises of it.** A key of a subscription that is asked for twice has one subscription at the outside system, and the same id is answered for it. A subscription that is asked to be removed twice is no error: one that is gone already is answered as removed. A provider may answer one id for more than one key of a subscription, where the outside system sends them by one road: an event that is handed in under the id is then for the triggers of each (§6).

**A deployment does not wait for upkeep.** It asks no outside system (deployments §3), so its revisions are live whatever upkeep then answers, and one outside system's failure holds back no other workflow's change. A live trigger whose subscription is not `listening` may start nothing, and the subscription's state and error say so to whoever deployed.

## 6. What a provider hands in

An outside system sends its events to the provider, at an address that the provider serves. The provider proves the request as the system has it proven, by a signature or otherwise, reads it into events, and hands each to intake with one call, `deliver`. Like the worker's three (worker §3), the call names the space and carries the protocol's version, which is read as worker §3 says, and its caller presents a credential, which access holds to the space. The [API](api.md) page says how the call is written (§7.3).

| Field | What it holds |
|---|---|
| `namespace` | the provider's namespace |
| `subscription` | the id of the subscription that the event came by (§5) |
| `id` | the event's own id at the outside system: a text of at least one character, the same each time the system sends the event again |
| `event` | the event, as JSON |

The call is settled in this order:

1. **Its caller.** It is refused where the caller may not hand in for the space. The provider is the sender whom intake's law asks to be proven (S2): it answers for the outside system's proof, and intake for the provider's.
2. **Its subscription.** intake finds the triggers of the namespace that want a subscription of that id as its registrations have them, which may be behind a deployment for a moment (deployments §7). Where it finds none, the call is answered `unlistened`. It makes no delivery, and intake keeps nothing of it but a count.
3. **Each trigger that it found,** in the order of their workflows' names and then of their nodes' ids. For each, intake makes one delivery, and the delivery is a start (starts §1): it comes from a provider, its trigger is of the provider's kind, its event is the event handed in, and its key is what the trigger's `key` gives, or the event's `id` where the trigger states none.

Each start is judged as every start is (starts §2), against what is live at that instant, and its event is held as §2 says. A start whose trigger is no longer live is refused. Each delivery has one verdict, as at the door (starts §4.3): `started`, `duplicate`, or `rejected` with why. A provider that does not know a verdict takes the event as handed in, as it does at each of the three: intake made the delivery and keeps it, and whoever may read the space finds what became of it in `deliveries` (API §7.3). The call is answered with one object for each delivery, in their order: the workflow's name, the trigger's id, the verdict, and the run's id where there is one. intake keeps of each delivery what it keeps of one at the door.

**An event that is handed in twice starts nothing twice.** The second call makes the same starts with the same keys, each is answered `duplicate` with the first's run (starts §3), and the provider is told the same runs. So a provider that cannot tell whether a call arrived makes it again. A trigger whose `key` a deployment changed between two hand-ins gives the second another key, and that one may start a run: a key that a trigger works out is the live trigger's to work out (starts §3). No order between events is promised: an outside system promises none.

**A workflow's keys are one set** (starts §3). Where an event is for two triggers of one workflow and both give it one key, the first of them starts the run and the second is answered with it.

## 7. In a rehearsal

A rehearsal asks no provider. A scenario delivers an event to a provider's trigger as it does to any trigger, and the event is held to the manifest's `event`. A rehearsal answers for a provider's action as for any effect: from one of the kind's examples, or from what its scenario says (manifest §4). A catalogue seldom holds an example, so a provider's manifest of an effect may hold none, and then the scenario says. A rehearsal that reaches a node of such a kind, and whose scenario says nothing for it, stops there and names the node that it could not answer for.

## 8. What the check refuses

Beside what the manifest page refuses, the check refuses a manifest of shape `trigger` in which:

1. `event` is left out, or the manifest holds a field that §2 does not name;
2. `config` declares a field named `event_schema`, `input_mapping` or `key`, which are a node's own beside it, or gives a position `x-takes` or `x-stated-by`;

and a manifest of any shape whose `connection` is neither `required` nor `optional`.

Beside what the document page refuses, it refuses a node which:

3. names a connection where its kind takes none, names none where its kind requires one, or names one that is not a text of 1 to 128 characters;
4. is a trigger of a provider's kind whose `event_schema` does not fit the manifest's `event`, or whose `key` holds a read of anything but `event`, or one that the check can prove does not give a text (types §2.4);
5. is a trigger of a provider's kind that wants the subscription which another trigger of its document wants: their kind, connection and `config` are the same, as a subscription's key holds them (§5).

A deployment refuses nothing more for a provider's kinds than for any other (deployments §8).

## 9. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| V1 | **A key, one subscription.** However often upkeep asks for a key of a subscription, its provider keeps one subscription for it at the outside system and answers one id | the cases that kinegraph's own libraries hold for a provider, run with a stand-in for the outside system against each provider that this repository holds. A provider that is written elsewhere is given the same cases, and its author runs them |
| V2 | **A removal stays owed.** A subscription that is no longer wanted and has an id is in the `unwanted` of every upkeep of its namespace until its provider answers that it is gone | a suite of properties over each store, with removals that fail |
| V3 | **Handed in twice, started once.** However often an event is handed in under one id, each trigger starts at most one run from it, for as long as the trigger gives the event the same key and that run's record is kept (S1) | the cases of `deliver`, with calls that race |

V1 is a provider's to keep, and V2 is intake's. V3 is intake's too, and rests on S1, which is runs'.

## 10. Words

These add to the words of the pages that this one builds on.

| Word | Meaning | Whose |
|---|---|---|
| **upkeep** | the job by which a provider is asked to make a space's subscriptions what its live triggers want | intake |
| **hand in** | what a provider does with an event that an outside system sent it: the call `deliver` | intake |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| integration, connector, plugin | provider |
| connected account | connection |
| trigger instance | subscription |
| sync, of subscriptions | upkeep |

## Why

**Why a provider runs outside the server.** Inside it, a provider and the credentials it holds for its outside system would be the engine's, and a new system would need a release of kinegraph. An adopter that already speaks to a system, with one writer of what is set there, would find a second writer in the engine undoing the first.

**Why a provider's actions and events are kinds, and not one general kind with the action as a field.** The type of the arguments would then depend on the values of other fields. That needs a second rule for types, a second part of the lock file, and a second thing for a deployment to carry. As kinds, a provider's actions are checked, locked, compared and deployed by the rules that every kind has.

**Why a connection stands beside `with`.** What `with` takes is the outside system's own, straight from its catalogue, and a field of kinegraph's among them would sooner or later meet a system that uses the same name. Beside `with`, every node of every provider says its account in one way.

**Why kinegraph keeps no connections.** A store of credentials with its sign-in is a product of its own, and every outside system that has accounts already is one. The name is enough for a document to be checked and for a job to say what it acts under.

**Why upkeep is a job, and not a list that a provider follows.** A list would ask every provider for a second loop that waits on the server, and for a credential that reaches every space that it serves. A job reaches a provider by the road on which its actions already do, and on a runner with queues of its own it wakes the provider's worker with no waiting loop.

**Why upkeep states the whole of what is wanted.** A provider that is told only what changed must keep what it was told before, and a provider with one writer for an account must see everything that is wanted there, or it stops the rest. Stated whole, a job that is lost costs nothing: the next says it all again.

**Why upkeep follows a deployment that changed nothing.** What is set at an outside system can be undone there by other hands. A deployment says what a space is to be, and its upkeep says the same of the outside system, so a deployment made again is the mend.

**Why a deployment does not wait for a subscription.** A deployment covers a space. Were it to wait, one outside system's failure would hold every other workflow's change, and a deployment could no longer be judged without asking anyone.

**Why an id that is answered for a key of a subscription no longer wanted is kept.** The provider has set something at the outside system by then. Were that result dropped, nothing would ever ask for its removal.

**Why a failed upkeep leaves a subscription its id.** The outside system may well still send, and what it sends must still find its triggers. The state says that the last upkeep could not confirm the subscription, and the id is what a delivery is found by.

**Why deliveries are intake's, and not each adopter's to turn into starts.** Which triggers an event is for, whether it came before, and what is kept of what arrived would then be written again by every adopter, each a little differently. Handed in, an event gets the key and the verdict that a request at the door gets, and is kept as one is.

**Why a trigger of a provider's kind has no filter of its own.** What a node writes under `with` is the outside system's own way to say which events it wants, and the system filters at the source. An event that arrives starts a run, and a workflow that wants fewer chooses in its first node. A run that started and ended there is also the record that the event came.

**Why a manifest from a catalogue may hold no example.** An example that a provider made up would teach a reader something false. The schemas are what the catalogue states, and a scenario says what a rehearsal answers.
