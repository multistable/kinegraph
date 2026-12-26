`crates/contexts/runs/processes/runner-temporal/` is the Temporal runner's own values, as Temporal runner §2, §4, §5 and §10 say: the ids that it gives Temporal, what it issues for each command of a step, what it takes of Temporal's outcome of an activity, and a value as it crosses Temporal. Each is a plain value of the crate's own: no library of Temporal's is named here. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **No id is the number that a library of Temporal's would count for itself (temporal §4):** a program's is the space, `/` and the run's id; an activity's is its key's text as `runs::hashed` writes it, 64 lower-case hexadecimal digits whatever the key holds; a write of the record's is `record/`, the step's number, `/` and the digits of `check::digest` of the step's commands, so two commands swapped give another id (E1); and a snapshot's piece's write and reading hold the snapshot's number and the piece's. Held by `a_program_s_id_is_its_space_a_slash_and_its_run_s_id`, `a_key_s_id_is_the_sha_256_of_its_text_in_lower_case_hexadecimal`, `a_key_of_any_characters_gives_sixty_four_hexadecimal_digits`, `a_record_write_s_id_holds_the_step_s_number_and_the_digest_of_its_commands`, `two_commands_swapped_give_another_digest` and `a_piece_s_write_and_reading_have_ids_of_the_snapshot_s_number_and_the_piece_s`.
- **Each command is issued as its row of temporal §4 says, and an activity has its attempt's options:** its type the kind as a node writes it, its queue that of the kind's namespace, both of its limits the attempt's `timeout_seconds`, a heartbeat at most 90 seconds apart, one attempt of Temporal's, and its one argument the job that a worker is handed, as `runs::Job::handed_out` makes it, without `deadline`. Held by `each_command_is_issued_as_its_row_says`, `an_activity_has_its_attempt_s_options`, `a_job_goes_to_the_queue_of_its_kind_s_namespace` and `the_argument_is_the_job_without_its_deadline`.
- **What a worker gave is taken as it gave it, for the machine to judge; a limit of Temporal's that ran out is the engine's failure of its error type; and what cannot be read is `Unread`, with its case.** Held by `a_completed_activity_gives_the_worker_s_result`, `an_application_failure_gives_the_worker_s_failure`, `each_timeout_gives_the_engine_s_failure_of_its_error_type` and `an_outcome_that_cannot_be_read_is_unread_with_its_case`.
- **A value crosses Temporal as its canonical form, encoded as `json/plain`, and any JSON is read.** Held by `a_value_is_written_in_its_canonical_form_as_plain_json`, `any_json_is_read` and `data_that_is_not_one_json_text_in_plain_json_is_unread_with_its_case`.
- **Change this file in the change that adds a rule of the runner's own.**

## Language

- **outcome**, of an activity: how Temporal says that it ended, completed with a result, failed with an application failure, or out of a limit of Temporal's. Not the agent page's outcome.
- **unread**, of what Temporal hands the runner: a value whose encoding is not `json/plain`, whose data is not one JSON text, or whose data nests deeper than anything read may (bounds §1); or an application failure with more than one detail, whose one detail is no object, or whose delay is past the most that a failure's wait may be. It holds `runs::Unread`'s two cases as two of its own. Not another hub's unread.

## Commands

```sh
cargo test --package kinegraph-runner-temporal  # the runner's own values, with no Temporal server and no runtime
```
