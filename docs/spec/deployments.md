# Deployments

How a revision comes to be live: what a deployment is given, how it is judged, what it makes, what a plan shows, and what becomes of the runs and the triggers of what it replaces. This page builds on [the document](document.md) and [the manifest](manifest.md), which say what a revision holds (manifest §5); on [the types](types.md), which say when a caller fits its callee (§2.7); on [the kinds](kinds.md), which state a call (§5) and a placeholder (§8); and on [starting a run](starts.md), which says what a start finds live (§2) and how the door finds a trigger (§4). It uses their words, and those that the [releases](releases.md) page defines: workflow, live, deployment, plan, change and refusal.

## 1. A workflow and its revisions

In a space, a workflow is known by its name, which is the `name` of its documents (document §1). A document under another name is another workflow: nothing carries revisions, runs or keys from one name to another.

A revision is a document together with the manifests of the kinds that it names and that are not kinegraph's own (manifest §5). **A revision is named by its digest.** That is the SHA-256 of the canonical form (document §1) of an object with two fields. `document` holds the document's digest. `kinds` is an object that holds one field for each kind that the document names and that is not kinegraph's own: the field's name is the kind and its version as a node writes them, as in `shop.refund@1`, and its value is the digest of that kind's manifest. It is always there, and is an empty object where the document names no such kind. A digest is written as text: `sha256:` and then its 64 hexadecimal digits, in lower case. kinegraph's own kinds are no part of a revision, since the check carries them with it, and the manifests of those that have one (manifest §1).

So one document beside the same manifests is one revision, whoever deploys it and however often, and a change to a manifest alone gives another (manifest §5).

A revision is never changed, and no deployment removes one. At most one revision of a workflow is live. A workflow that has no live revision is *retired*: it keeps its name and its revisions, and a later deployment may make one of them, or a new one, live.

## 2. What a deployment is given

A deployment is one act on one space. It is given:

- **The workflows that it states.** Each is stated in one of two ways: by a document, or by a workflow's name with the digest of a revision that the workflow already has. No two are of one name.
- **The manifests of the kinds that its documents name:** one for each kind and version that is not kinegraph's own, and no other. A revision that is stated by its digest has its own, and none is given for it.
- **Whether it prunes.** A deployment that *prunes* retires every workflow that is live in the space and that it does not state. One that does not prune leaves those as they are. A deployment prunes only where it says so.
- **Labels and evidence.** Labels are as a start's (starts §1). *Evidence* is one JSON object that whoever deploys attaches for a reader, such as the results of the scenarios that it ran, and it is held to a value's bound ([bounds](bounds.md) §1): what is given with evidence past that bound is `malformed`, at `/evidence`. releases keeps both with the deployment as the values that they were given, and reads neither.

*What a deployment would leave* is the set of revisions that would be live in the space once it is made: the ones that it states, and, where it does not prune, the live revision of each workflow that it does not state.

Whether a principal may deploy in a space is [access](access.md)'s to say, and is settled before anything on this page.

## 3. How a deployment is judged

A deployment is judged in three stages, in this order. A stage that finds a reason to refuse is the last, and the refusal gives every reason that the stage found (§8). So an author sees at once all that is wrong at one stage, and nothing is judged together that is not right alone.

1. **What it was given:** the workflows that it states and the manifests, as §2 says.
2. **Each document alone.** The check reads each document beside the manifests that the deployment gave, and the document of each revision that is stated by its digest beside that revision's own. It is the check that a document gets anywhere (types, statement 1), and each of its findings is a reason. A document that holds a placeholder is refused here (kinds §8). The check alone leaves to the third stage what only a callee can settle: whether a call's `arguments` fit, a call's ports, what the caller reads of its callee, and a message edge's receive (document §3, types §2.7).
3. **The workflows together** (§4), over what the deployment would leave.

A deployment that passes the three is made (§5), and nothing else refuses one. A deployment asks no outside system. It does not look for a worker that carries a kind, for the runner that a mounted kind names, nor for a secret that a node names: each is met where the work is done, and its lack fails the attempt that needs it ([worker](worker.md) §4).

The server reads a kept revision's texts before it uses them: those of a revision that a deployment states by its digest, of a live one that a deployment replaces, of the live one that a start runs (starts §2), where the server holds no graph that it checked of that revision in the space, and of one that a client asks for (API §7.2). Texts are not that revision's where the check's parse does not read one of them, where their document does not name the revision's workflow, where a manifest among them does not state a kind and a version as a node writes them, or states those that another states, or where the document and the manifests do not make the digest that they were kept under, formed as §1 forms a revision's with a field for each manifest kept. Where a deployment states the revision by its digest, or a start runs it, they are not that revision's either if they pass the check and the revision that the check makes of them has another digest. Such texts are *astray*. They are no finding of the check and no reason of §8, since the person who deploys cannot mend them: the server makes nothing of them and answers `internal_error` (API §4). A build reads every revision that a release kept as right, under the same digest (versions §2, U1), so such texts come of a store that no longer holds what was kept, or of a fault of the build.

## 4. The workflows together

These five are judged over what a deployment would leave:

1. **Every call has its callee.** The workflow that a call names is one that the deployment would leave live, and it has an `on_call` trigger (kinds §5).
2. **Every caller fits its callee** (types §2.7). The call's `arguments` fit the callee's input schema. Each port of the call, other than `completed` and `failed`, is an emit of the callee. Each read of what the callee gave, an emission or its output, is typed by the callee's interface, and fits where it goes as any read does (types §2.3). Each message edge names a receive of the callee, and its payload fits that receive (document §3).
3. **A call inside a region** has no port for an emit whose `cap` is above 1 (kinds §5).
4. **No workflow calls itself, at any remove.** The calls among the workflows make no cycle.
5. **No two triggers share a slug** (starts §4.4).

A workflow that the deployment does not state is judged with the rest. So a callee that changes is judged against each caller that stays live, and a callee cannot be retired from under a caller that stays.

## 5. What a deployment makes

A deployment is made whole or not at all. One that is refused changes nothing, and releases keeps nothing of it: the refusal is its answer. One that is made does all of this as one act:

- For each workflow that it states, the revision stated becomes the live one, and is kept first where it is new. Where it is the live one already, nothing changes for that workflow.
- Where it prunes, each live workflow that it does not state is retired.
- Each workflow whose live revision is another than before, or none, is one change (§6).
- The deployment itself is kept, under its number in the space (§7): who made it; when, which is the server's clock as it took the request; whether it pruned; its labels and its evidence; and its changes.

The deployments of one space are made one after another, each judged against the space as the one before it left it.

A deployment that states what is live already makes no change. It is kept and numbered as any other is, and its labels say what the space was last compared with.

## 6. A plan

A plan is what a deployment would change, shown before it is made ([releases](releases.md)). It is had by judging the deployment and not making it: a plan is given what a deployment is given, and it is answered with the refusal that the deployment would get, or with the changes that it would make. A change is one of three:

| Change | What it says |
|---|---|
| a workflow is **added** | it has no live revision, and would have one |
| a workflow is **retired** | it has a live revision, and would have none |
| a workflow is **changed** | its live revision would be another, and the change says what differs between the two |

What differs between two revisions is said in three lists. The first names, by its id, each node that only one of the two documents has, and each node that both have and whose objects differ. The second names each other field of the document that differs, such as `edges` or `output`. The third names each kind that only one of the two names, and each whose manifest differs. Two values differ where their canonical forms do (document §1), so every difference between two revisions is in at least one of the lists.

A workflow whose live revision would stay is no change, and a plan does not name it.

A plan binds nothing. It answers for the space as it stands when it is asked, and a deployment is judged again when it is made. Where the space did not change in between, the deployment makes exactly the changes that its plan showed (law D4). A deployment that is made is answered with the changes that it made.

## 7. Runs, calls and triggers, after a deployment

**A deployment changes no run.** A run keeps the revision that it started from, with its manifests, to its end (manifest §5): whether that revision is still live, another is, or the workflow is retired. To stop a run is an act on the run, and no deployment does it.

**A start** that is taken after a deployment runs what is live then (starts §1). A start of a retired workflow is refused, and one whose key names a run is still answered with that run (starts §2).

**A call** chooses its callee when it fires (kinds §5). So a run that started before a deployment may call a revision that became live after it. The deployment judged the callers that it left live against that callee. It did not judge the runs of an earlier revision that are still in flight. For those, the call's arguments are validated when it fires (types §2.7), a read of what the newer callee no longer gives is missing (types §2.6), a port for an emit that it no longer has never emits (machine §2), and a call of a retired workflow closes on `failed`.

**The deployments of a space are numbered** in the order in which they were made, from 1 to 4,294,967,295 and with no gap: only a deployment that is made takes a number, and one that is refused, or a plan, takes none. Each holds its changes in the order of their workflows' names, and a change says its workflow and the revision that is live after it, or that none is. A reader that has read up to a number asks for the deployments after it. A space whose last deployment has the number 4,294,967,295 is given no other: a deployment there that no stage refuses is `unavailable`, and makes nothing.

**A reader that keeps a list of its own learns from them,** as intake does for its registrations (starts §4.4). It sees every deployment, the one that changed nothing too, so what it must do at each deployment it can do at each. A reader that does not know the word by which a change says which of the three it is (§6), its `change` (API §7.2), takes what is live from the change alone: the revision that it names, and none where it names none. Such a list is behind for a moment after a deployment. Until it catches up, the door finds a trigger and proves its sender as the registration has them (starts §4.3). The start that a delivery makes is then judged against what is live at that instant, as every start is (starts §2), and is refused where the trigger is no longer live. So a sender is still proven as the revision before asked, for no longer than its registration is behind.

## 8. What a deployment refuses

A refusal says which stage refused, and gives each reason of that stage with every workflow that the reason is about: the caller and its callee, the two whose triggers share a slug, each workflow of a cycle. A stage and a reason are each said by a name, which this list gives. The reasons come in the order of this list, and within one item by the workflows' names, a reason that names no workflow after those that do. A reason about a manifest, of item 3 or of item 4, names no workflow. Within one item, reasons that name no workflow come in the order in which the deployment gives what they are about. The reasons of one refused manifest, and of one refused document, one for each finding, come as the check orders the findings of one ([types](types.md) §3). The [API](api.md) page says how a refusal is written (§7.2).

At the first stage, `given`:

1. `name_twice`: two of the workflows that it states have one name;
2. `digest_unknown`: a workflow is stated with a digest that is not written as §1 says, or that names no revision of that workflow;
3. `manifest_unasked`: a manifest is given of a kind and version that none of the documents it was given names, or of a kind that is kinegraph's own, or two are given of one kind and version. It comes once for each kind and version, and stands where the first manifest that it refuses is given. It refuses every manifest of a kind that is kinegraph's own, every one of a kind and version that none of the documents names, and of any other kind and version each one after the first;
4. `manifest_refused`: a manifest that the check refuses (manifest §7), where item 3 has not refused it already.

At the second, `alone`:

5. `document_refused`: a document that the check refuses, with the check's findings as the reasons. A kind that a document names and that no manifest was given for is one of them (document §2);
6. `placeholder`: a document that holds a placeholder.

At the third, `together`:

7. `callee_not_live`: a call whose callee would not be live, or has no `on_call` trigger;
8. `caller_unfit`: a caller that does not fit its callee: in its `arguments`, in a port that is no emit of the callee, in a read that the callee's interface does not type or that does not fit where it goes, or in a message edge whose `receive` is no receive of the callee or whose payload does not fit it;
9. `call_port_cap`: a call inside a region with a port for an emit whose `cap` is above 1;
10. `call_cycle`: calls that make a cycle;
11. `slug_twice`: two triggers with one slug.

## 9. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| D1 | **Whole or not at all.** A deployment that is refused changes nothing. One that is made is made whole: no reader finds some of its revisions live and others not yet, nor a deployment under its number with only some of its changes | a suite of properties over each store, with a failure planted at each write; so far the suite of the port that keeps deployments, which `an_adapter_that_keeps_to_the_port_passes` runs over an adapter of the port's own tests that keeps in memory, `over_a_file_it_keeps_to_the_port_of_the_deployments` over SQLite in a file, and `an_adapter_with_a_fault_breaks_its_clause` holds to each of its clauses, over two things alone: a deployment over a number that is not the space's last keeps nothing, and one that was kept is read back whole once its keep has returned; a keep that SQLite refuses part of the way through, at its revision by `a_keep_whose_live_revision_sqlite_refuses_keeps_nothing` and at one of its changes by `a_keep_whose_changes_sqlite_refuses_keeps_nothing`; a keep made from inside a keep at each of its steps, by `a_keep_compares_and_keeps_in_one_transaction`; and a keep made at each step of a read, which reads one deployment whole or none of it, by `what_is_live_is_read_as_of_one_deployment` and `the_revisions_asked_for_are_read_as_of_one_state`; with no generated deployments, a failure planted at two writes alone, and no read made at each step of a keep |
| D2 | **One live revision.** A workflow has at most one live revision at every instant, and a start or a call finds that one or none | a suite of properties over each store, with deployments and starts that race; so far `of_two_revisions_of_one_workflow_the_later_stands`, over what is live alone; the clause `Later` of the same suite, by the same tests, where a later deployment's revision is the live one; and `of_two_kept_at_once_over_one_number_one_is_kept_and_the_other_has_moved`, a race of two keeps over SQLite; the clause `LiveOf` of that suite, by the same tests, where a workflow's live revision is answered by its digest, whichever of its revisions kept is live, and none where the space has none; and `a_workflow_s_live_revision_is_the_one_that_its_last_deployment_made_live`, over the use case that reads it; with no start or call that races |
| D3 | **A digest, one revision.** A revision is never changed, and one document beside the same manifests is one revision however often it is deployed | a suite of properties over generated documents and manifests; so far `a_digest_is_one_revision`, over generated pairs of values that are equal though written apart, each given by a transform's document beside one manifest and beside another |
| D4 | **A plan is what is made.** For a space as it stands, the changes that a plan shows are the changes that the deployment given the same makes, and a plan's refusal is that deployment's | a suite of properties over generated spaces; so far `a_plan_shows_the_changes_and_the_refusal_that_its_deployment_then_gets`, over three spaces as they stand and each body of no workflow, of one, or of two in either order, from seven, with a manifest and with none, pruning and not; and `a_plan_changes_nothing_and_takes_no_number`, that a plan leaves what is live as it was and takes no number; with no generated space |
| D5 | **Twice is once.** A deployment that is made again on the space that it left makes no change | the same suite; so far `twice_is_once`, over generated spaces of what is live and generated lists of up to six revisions of three workflows, pruning and not, given to be made with no judgment before |
| D6 | **What is live fits together.** After every deployment, the live revisions of a space pass the five of §4 | a suite of properties over generated sequences of deployments |

The six are releases' to keep.

## 10. Words

These add to the words of the pages that this one builds on.

| Word | Meaning | Whose |
|---|---|---|
| **retired** | of a workflow: with no live revision | releases |
| **prune** | of a deployment: to retire every live workflow that it does not state | releases |
| **evidence** | what whoever deploys attaches to a deployment for a reader; releases never reads it | releases |
| **astray** | of kept texts: not the revision that they were kept as (§3) | releases |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| rollback | a deployment that states an earlier revision by its digest |
| publish, of a workflow | deploy |
| active, inactive, paused | live, retired |
| delete, of a workflow | retire. Nothing removes a workflow or a revision |

## Why

**Why a revision is named by a digest.** A counter says that something changed each time someone deployed, so a second deployment of the same tree looks like news. A digest says what the revision is: the same content is the same revision, on every server.

**Why the digest covers the manifests.** A run does what its document and its kinds' manifests say together (manifest §5). One document beside two manifests of a kind checks in two ways, so it is two revisions.

**Why a deployment is judged in stages, each with every reason.** An author who is told one fault at a time deploys once for each. But a caller cannot be judged against a callee whose own document does not pass, so what is wrong together is looked for only among documents that are right alone.

**Why a deployment asks no outside system.** One that waited for another system could be made and still have failed: its revisions live, and what is kept of it saying that it did not go through. What another system must be told follows from the deployments, as their reader learns of them (§7), and is the work of whoever speaks to that system, as intake speaks to a provider. So a deployment has two outcomes, made or refused, and neither is half of one.

**Why a deployment stops no run.** It says what a new run starts from. A deployment that refused to retire a workflow while runs of it are in flight would wait on work that may take weeks, and one that stopped them would be two acts under one permission. A principal that wants them stopped stops them.

**Why pruning is asked for.** A deployment of one document, from an author's own machine, must not retire every other workflow of the space. A job that deploys a repository's whole tree prunes, so that what is live is what the tree holds.

**Why a callee must be live for its callers.** The other rule lets a caller go live that cannot work until something else is deployed, and its first runs fail at the call. A deployment covers a space, so a caller and its callee can always arrive together ([releases](releases.md)).

**Why a cycle is refused though a call's depth is capped.** The cap ends a cycle after five calls, as a failure in every run that enters it. The deployment sees every workflow of the space, so it says so once, before any run.

**Why a plan binds nothing.** A plan that reserved the space until its deployment came would need a time at which it lapses, and a rule for the deployment that comes after it. Judging the deployment again costs one more check, and a plan that has gone stale shows itself in changes that differ.

**Why a deployment with no change is kept.** Its labels say what the space was last compared with, such as a commit. Kept only when something changed, the newest deployment would name an older commit than the one that the space matches.

**Why an earlier revision is deployed like any other.** What it calls, and what calls it, may have changed since it was live. Stated by its digest, it is judged against the space as it stands, and a plan shows what making it live again would change.
