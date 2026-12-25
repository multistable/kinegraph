`crates/contexts/releases/api/release-calls/` is releases' call `deploy`, as API §7.2 states it: a body read and the use case's answer replied. [The releases hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A body is held to the call's definition in its published schema by the one validator before its type reads it,** and what the schema refuses is `malformed` with the first violation: `prune`, `labels` and `evidence` among it, which this build does not take; what it passes, the deployment's stages alone judge. Held by `every_body_that_the_schema_refuses_is_malformed_at_its_place` and `each_body_that_the_schema_passes_reaches_the_deployment`.
- **A body is read within 16,777,216 bytes, the call's own bound, past every other call's.** Held by `a_body_past_two_mib_is_read_and_one_past_sixteen_is_too_large`.
- **The call needs the permission `deploy`.** Held by `the_call_needs_the_permission_deploy`.
- **What the use case gives is replied as API §4 says:** the number and the changes as JSON; `deployment_refused` with the refusal whole; `unavailable`, with no `Retry-After`, where what keeps the deployments did not serve the call; and `internal_error` where it cannot read back what it holds, said once at `error` with the space and no value. Held by `a_first_deployment_is_replied_to_with_its_number_and_each_workflow_added`, `a_deployment_that_states_what_is_live_is_numbered_next_and_changes_nothing`, `a_refused_deployment_is_deployment_refused_with_its_stage_and_reasons` and `a_store_that_does_not_serve_is_unavailable_and_one_that_cannot_read_back_is_internal_error`.
- **Change this file in the change that adds a call, or a rule of its own.**
