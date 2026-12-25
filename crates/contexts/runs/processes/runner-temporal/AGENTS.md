`crates/contexts/runs/processes/runner-temporal/` is the Temporal runner's own values, as Temporal runner §2, §4, §5 and §10 say: the ids that it gives Temporal, what it asks of Temporal for each command of a step, what it takes of Temporal's outcome of an activity, and a value as it crosses Temporal. Each is a plain value of the crate's own: no library of Temporal's is named here. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **Every id that the runner gives Temporal is made from a run's id or from a key of the machine's, and never counted:** a program's is the space, `/` and the run's id; an activity's is the SHA-256 of its key's text, 64 lower-case hexadecimal digits whatever the key holds; a write of the record's is `record/`, the step's number, `/` and the SHA-256 of the step's commands' canonical form, 64 lower-case hexadecimal digits, so two commands swapped give another id (E1); and a snapshot's piece's write and reading hold the snapshot's number and the piece's. Held by `a_program_s_id_is_its_space_a_slash_and_its_run_s_id`, `a_key_s_id_is_the_sha_256_of_its_text_in_lower_case_hexadecimal`, `a_key_of_any_characters_gives_sixty_four_hexadecimal_digits`, `a_record_write_s_id_holds_the_step_s_number_and_the_digest_of_its_commands`, `two_commands_swapped_give_another_digest` and `a_piece_s_write_and_reading_have_ids_of_the_snapshot_s_number_and_the_piece_s`.
- **Each command is asked of Temporal as its row of temporal §4 says, and an activity has its attempt's options:** its type the kind as a node writes it, its queue that of the kind's namespace, both of its limits the attempt's `timeout_seconds`, a heartbeat at most 90 seconds apart, one attempt of Temporal's, and its one argument the job that a worker is handed without `deadline`. Held by `each_command_is_asked_of_temporal_as_its_row_says`, `an_activity_has_its_attempt_s_options`, `a_job_goes_to_the_queue_of_its_kind_s_namespace` and `the_argument_is_the_job_without_its_deadline`.
- **What a worker gave is taken as it gave it, for the machine to judge; a limit of Temporal's that ran out is the engine's failure of its error type; and what cannot be read is `Unread`, with its case.** Held by `a_completed_activity_gives_the_worker_s_result`, `an_application_failure_gives_the_worker_s_failure`, `each_timeout_gives_the_engine_s_failure_of_its_error_type` and `an_outcome_that_cannot_be_read_is_unread_with_its_case`.
- **A value crosses Temporal as its canonical form, encoded as `json/plain`, and any JSON is read.** Held by `a_value_is_written_in_its_canonical_form_as_plain_json`, `any_json_is_read` and `a_payload_that_is_not_one_json_text_is_unread_with_its_case`.
- **Change this file in the change that adds a rule of the runner's own.**

## Language

- **asked**, of a command: what the runner asks of Temporal for it, as temporal §4's table says.
- **unread**, of what Temporal hands the runner: a payload that is not one JSON text encoded as `json/plain`, or an application failure whose details or delay no failure of the worker's can hold.

## Commands

```sh
cargo test --package kinegraph-runner-temporal  # the runner's own values, with no Temporal server and no runtime
```
