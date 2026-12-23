`crates/contexts/releases/application/deploying/` is what releases' calls ask: to deploy, and to read what was deployed (API §7.2); in this build, a deployment, a space's workflows and one of its revisions, each over `ports/kept-deployments`, with why it answers none. [The releases hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **`deploy` keeps the deployment that a body states as its space's next, judged by the first two stages against what is live, and answers its number and its changes:** each document and manifest stated is written as text and read by the check's parse; a revision made live from a document is kept as that text and the texts of the manifests of the kinds that it names, and one stated by its digest as the texts kept under it, byte for byte. Where another deployment was kept in the space since what is live was read, `NotKept::Moved`, it is judged again against the space as that one left it (deployments §1), with no bound of its own. A stage's refusal is `NotDeployed::Refused`; texts that `Kept::revision` does not read are the store's fault, `NotDeployed::Unreadable`; and what the port answers stands. Held by `a_first_deployment_adds_each_workflow_and_is_numbered_1`, `a_deployment_changes_what_it_states_and_one_of_what_is_live_changes_nothing`, `a_revision_stated_by_its_digest_is_made_live_again_as_it_was_kept`, `a_refused_deployment_is_said_so_and_nothing_of_it_is_kept`, `a_deployment_that_another_was_kept_before_is_judged_again`, `a_store_that_does_not_serve_the_call_or_cannot_read_is_said_so` and `texts_kept_that_are_not_the_revision_make_no_deployment`.
- **`workflows` lists a space's workflows in pages, as API §5 says a list is:** in the order of their names as their bytes compare, each with its live revision's digest; at most `limit`, 50 where it is left out, read as its nearer bound where it is past 1 to 100; and `next`, the name of a page's last, where more remain and only then. `next` is read back as `after` by the name that it is, so an `after` not written as a workflow's name is `NotListed::AfterNotMade`, before what keeps the deployments is asked; one written as a name, of a workflow of the space or not, is read past, as the port reads it. Held by `a_space_s_workflows_are_listed_in_pages_that_say_next_where_more_remain`, `a_page_holds_50_where_limit_is_left_out_and_its_bound_where_it_is_past_it`, `an_after_not_written_as_a_workflow_s_name_was_not_made_by_the_server` and `an_after_written_as_a_name_that_no_workflow_has_is_read_past`.
- **`revision` answers a revision as it was kept,** its document and its manifests in the order kept, read and held to its workflow and its digest, not checked, by `Kept::revision`, as every kept text is read; one not kept for its workflow under its digest is `NotAnswered::NotFound`, and texts not so read, a text that is no JSON object or names a key twice among them, are the store's fault, `NotAnswered::Unreadable`. Held by `a_revision_is_answered_with_its_document_and_its_manifests_as_kept`, `a_revision_no_longer_live_is_answered_as_it_was_kept`, `a_revision_not_kept_for_its_workflow_under_its_digest_is_not_found`, `kept_texts_not_read_as_the_revision_are_unreadable` and `texts_that_are_not_the_revision_kept_are_unreadable`.
- **Change this file in the change that adds a use case, or a rule of its own.**

## Language

Reads a list, its `limit`, `after` and `next`, as API §5 says them. Owns no word of its own.

## Commands

```sh
cargo test --package kinegraph-deploying  # what releases' use cases answer, over the port's adapter in memory
```
