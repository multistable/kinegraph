`crates/contexts/releases/application/deploying/` is what releases' calls ask: to deploy, and to read what was deployed (API §7.2); in this build, a space's workflows and one of its revisions, each over `ports/kept-deployments`, with why it answers none. [The releases hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **`workflows` lists a space's workflows in pages, as API §5 says a list is:** in the order of their names as their bytes compare, each with its live revision's digest; at most `limit`, 50 where it is left out, read as its nearer bound where it is past 1 to 100; and `next`, the name of a page's last, where more remain and only then. `next` is read back as `after` by the name that it is, so an `after` not written as a workflow's name is `NotListed::AfterNotMade`, before what keeps the deployments is asked; one written as a name, of a workflow of the space or not, is read past, as the port reads it. Held by `a_space_s_workflows_are_listed_in_pages_that_say_next_where_more_remain`, `a_page_holds_50_where_limit_is_left_out_and_its_bound_where_it_is_past_it`, `an_after_not_written_as_a_workflow_s_name_was_not_made_by_the_server` and `an_after_written_as_a_name_that_no_workflow_has_is_read_past`.
- **`revision` answers a revision as it was kept,** its document and its manifests in the order kept, read and held to its workflow and its digest, not checked, by `Kept::revision`, as every kept text is read; one not kept for its workflow under its digest is `NotAnswered::NotFound`, and texts not so read, a text that is no JSON object or names a key twice among them, are the store's fault, `NotAnswered::Unreadable`. Held by `a_revision_is_answered_with_its_document_and_its_manifests_as_kept`, `a_revision_kept_with_a_manifest_that_its_document_does_not_ask_for_is_answered_as_kept`, `a_revision_no_longer_live_is_answered_as_it_was_kept`, `a_revision_not_kept_for_its_workflow_under_its_digest_is_not_found`, `kept_texts_not_read_as_the_revision_are_unreadable` and `texts_that_are_not_the_revision_kept_are_unreadable`.
- **Change this file in the change that adds a use case, or a rule of its own.**

## Language

Reads a list, its `limit`, `after` and `next`, as API §5 says them. Owns no word of its own.

## Commands

```sh
cargo test --package kinegraph-deploying  # what releases' use cases answer, over the port's adapter in memory
```
