`crates/contexts/releases/` is the context releases: what is live, and how it got there. Its page is [`docs/spec/releases.md`](../../../docs/spec/releases.md), and its deployments' [`docs/spec/deployments.md`](../../../docs/spec/deployments.md). The hubs above it hold for it too.

## Rules

- **releases uses graphs and access, and no context above it: it never asks runs.** Held by the check `map`.
- **What a deployment refuses and makes reads no clock, no store and no network:** what it is given, what is live in a space and the revisions kept under the digests that it states are given to it as values, and its refusal or what it makes comes back as one; `domain/deployments` takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **Only a checked graph, with the document that the check read, makes a revision,** so nothing that the check did not take is made live: `Revision` has private fields, and `Revision::new` refuses a document whose digest is not the graph's. Held by `a_document_that_is_not_the_graph_s_makes_no_revision` and the type's private fields. Inside the crate, `Revision::checked` takes the graph that `alone` has just made of that document, with no comparison: held by a reader.
- **A revision is named by the digest of the object of deployments §1,** `document` and `kinds`, and the check hashes it: releases takes no hash of its own. kinegraph's own kinds are no part of it. Held by `a_revision_is_named_by_its_document_s_digest_and_its_kinds_manifests`, whose digests were worked out apart from the crate; one document beside the same manifests is one revision however it is written, and a change to a manifest alone gives another (law D3), by `a_digest_is_one_revision`.
- **A workflow has one live revision at most** (law D2): `Live` holds one for each workflow, and of two given, the later stands. Held by `of_two_revisions_of_one_workflow_the_later_stands`.
- **Each revision stated becomes its workflow's live one:** a workflow that had none is added, one whose live revision was another is changed, and one whose live revision is the one stated is no change; a workflow that is not stated stays as it is, since this build does not prune and so retires none (deployments §5, §6). Held by `a_workflow_with_no_live_revision_is_added`, `a_workflow_whose_live_revision_is_another_is_changed` and `a_revision_live_already_is_no_change_and_what_is_not_stated_stays`.
- **The changes, and the revisions made live, stand in the order of their workflows' names as text** (deployments §7). Held by `the_changes_stand_in_the_order_of_their_workflows_names`.
- **What differs between two revisions is said in three lists** (deployments §6): each node, by its id, that only one document has or whose objects differ; each other field of the document that only one has or whose values differ; and each kind, with its version, that only one names or whose manifest differs. Two values differ where their canonical forms do, as their digests say; each list stands in the order of its names as text, a kind by its name and then its version, each as text. Held by `a_node_only_one_has_or_whose_object_differs_is_named_by_its_id`, `another_field_that_differs_is_named` and `a_kind_only_one_names_or_whose_manifest_differs_is_named`, which holds the order of the kinds.
- **A deployment made again over the space that it left makes no change** (law D5). Held by `twice_is_once`.
- **The first stage refuses each name stated twice, each digest not written as §1 says or that names no kept revision of its workflow, each manifest unasked and each finding of a manifest refused, in that order** (deployments §8); a manifest unasked is not judged again, of a kind and version given twice the first is judged, and reasons that name no workflow stand in the order given. This build reads no `node_kinds`, so a manifest of a kind that a node lists only in the field so marked is `manifest_unasked` until the check takes a process. Held by `a_stage_that_finds_a_reason_is_the_last_and_its_reasons_stand_in_the_page_s_order`, `two_workflows_of_one_name_are_name_twice`, `a_digest_that_names_no_kept_revision_of_its_workflow_is_digest_unknown`, `an_unasked_manifest_is_manifest_unasked_once_for_its_kind_and_not_judged_again` `each_finding_of_a_refused_manifest_is_manifest_refused` and `a_kind_named_only_in_a_field_marked_node_kinds_is_manifest_unasked_in_this_build`.
- **A stage that finds a reason is the last, and gives every reason that it found.** Held by `a_stage_that_finds_a_reason_is_the_last_and_its_reasons_stand_in_the_page_s_order`.
- **The second stage checks each document stated beside the manifests given, and a kept revision's document beside its own, each parsed again from the text that was kept, leaving out a kept manifest that the parse or the check refuses now;** each finding, the parse's too, is `document_refused`, by the workflows' names, a document with no readable name after. Held by `each_finding_of_a_document_is_document_refused_by_the_workflows_names`, `a_kind_with_no_manifest_given_is_document_refused`, `a_revision_stated_by_its_digest_is_checked_again_beside_its_own_manifests` and `a_kept_text_that_the_parse_refuses_now_is_refused_at_alone`.
- **`placeholder` and the third stage wait on the check:** it refuses a placeholder, a call, `on_call` and a trigger with a slug as not checked, so each is `document_refused`; each gets its own case where the check takes it. Held by `a_placeholder_and_each_kind_of_the_third_stage_are_refused_at_alone`.
- **What passes both stages makes what `make` makes of its revisions.** Held by `a_deployment_that_passes_makes_what_make_makes`.
- **What keeps the deployments judges nothing:** a revision is kept as the texts that were given, and read back byte for byte, so a build judges again whatever it reads. A deployment is kept all of it or none of it, numbered in its space from 1 with no gap, and only over the number that it was judged against; a revision is never changed or dropped, and is found for its own workflow alone. Held by the port's suite, which each adapter passes and `an_adapter_that_keeps_to_the_port_passes` runs, and by `an_adapter_with_a_fault_breaks_its_clause`, which holds the suite to each clause.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `ports/kept-deployments`: the port by which releases keeps the deployments of each space and the revisions that they made live, and reads back what is live, a revision by its digest and the space's workflows; the suite that each adapter passes, and `at_once`, which runs it with no runtime; and, in its tests, `keeping.rs`, an adapter in memory that the tests of its callers include by its path.
- `domain/deployments`: what a deployment refuses, by its first two stages (deployments §3, §8), and what it makes: the revisions that it states, each a checked graph with its manifests and named by its digest, made live over what is live in a space, with the changes that it makes and what differs in each (deployments §1, §5, §6).

## Language

Owns the words that [its page](../../../docs/spec/releases.md) lists, each as the page that it names defines it.

Reads from below: a space's name, from access's format; what a document names, the check of a document and of a manifest alone, the lock file of manifests, the checked graph, its manifests, the document that the check read and a digest, from graphs' check; a workflow's name, a node's name, a kind with its version, a digest and a finding, from graphs' format; the refusal and its reasons, a change and what differs in it, from releases' format.

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-deployments  # what a deployment refuses and makes, and the laws D3 and D5
cargo test --package kinegraph-kept-deployments  # the port's suite, against an adapter that keeps to it and each fault
```
