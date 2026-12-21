`crates/contexts/releases/` is the context releases: what is live, and how it got there. Its page is [`docs/spec/releases.md`](../../../docs/spec/releases.md), and its deployments' [`docs/spec/deployments.md`](../../../docs/spec/deployments.md). The hubs above it hold for it too.

## Rules

- **releases uses graphs and access, and no context above it: it never asks runs.** Held by the check `map`.
- **What a deployment makes reads no clock, no store and no network:** what is live in a space is given to it as a value, and what it makes comes back as one; `domain/deployments` takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **Only a checked graph, with the document that the check read, makes a revision,** so nothing that the check did not take is made live: `Revision` has private fields, and `Revision::new` refuses a document whose digest is not the graph's. Held by `a_document_that_is_not_the_graph_s_makes_no_revision` and the type's private fields.
- **A revision is named by the digest of the object of deployments §1,** `document` and `kinds`, and the check hashes it: releases takes no hash of its own. kinegraph's own kinds are no part of it. Held by `a_revision_is_named_by_its_document_s_digest_and_its_kinds_manifests`, whose digests were worked out apart from the crate; one document beside the same manifests is one revision however it is written, and a change to a manifest alone gives another (law D3), by `a_digest_is_one_revision`.
- **A workflow has one live revision at most** (law D2): `Live` holds one for each workflow, and of two given, the later stands. Held by `of_two_revisions_of_one_workflow_the_later_stands`.
- **Each revision stated becomes its workflow's live one:** a workflow that had none is added, one whose live revision was another is changed, and one whose live revision is the one stated is no change; a workflow that is not stated stays as it is, since this build does not prune and so retires none (deployments §5, §6). Held by `a_workflow_with_no_live_revision_is_added`, `a_workflow_whose_live_revision_is_another_is_changed` and `a_revision_live_already_is_no_change_and_what_is_not_stated_stays`.
- **The changes, and the revisions made live, stand in the order of their workflows' names as text** (deployments §7). Held by `the_changes_stand_in_the_order_of_their_workflows_names`.
- **What differs between two revisions is said in three lists** (deployments §6): each node, by its id, that only one document has or whose objects differ; each other field of the document that only one has or whose values differ; and each kind, with its version, that only one names or whose manifest differs. Two values differ where their canonical forms do, as their digests say; each list stands in the order of its names as text, a kind by its name and then its version. Held by `a_node_only_one_has_or_whose_object_differs_is_named_by_its_id`, `another_field_that_differs_is_named` and `a_kind_only_one_names_or_whose_manifest_differs_is_named`.
- **A deployment made again over the space that it left makes no change** (law D5). Held by `twice_is_once`.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/deployments`: what a deployment makes: the revisions that it states, each a checked graph with its manifests and named by its digest, made live over what is live in a space, with the changes that it makes and what differs in each (deployments §1, §5, §6).

## Language

Owns the words that [its page](../../../docs/spec/releases.md) lists, each as the page that it names defines it: **workflow**, **live**, **deployment**, **plan**, **change** and **refusal**, and **revision**, **retired**, **prune** and **evidence**. In the code, a revision is `Revision`, and what is live in a space is `Live`.

Adds, each with the sentence of the page that says it:

| Word | Meaning | The page |
|---|---|---|
| **made** | of a deployment: passed and done, whole; what it makes is `Made`, and `make` makes it | "A deployment that passes the three is made (§5), and nothing else refuses one." (deployments §3) |
| **stated** | of a workflow, or its revision: one that a deployment names to be live | "The workflows that it states. Each is stated in one of two ways: by a document, or by a workflow's name with the digest of a revision that the workflow already has." (deployments §2) |

Reads from below: the checked graph, its manifests, the document that the check read and a digest, from graphs' check; a workflow's name, a node's name, a kind with its version and a digest, from graphs' format; a change and what differs in it, from releases' format.

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-deployments  # what a deployment makes, and the laws D3 and D5
```
