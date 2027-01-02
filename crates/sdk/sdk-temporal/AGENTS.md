`crates/sdk/sdk-temporal/` is `kinegraph-sdk-temporal`, what a worker written in Rust needs to serve the Temporal runner ([worker page](../../../docs/spec/worker.md) §5): what it is told of Temporal, judged where it starts; how it reaches Temporal; and the jobs that it takes from Temporal's queues, does and gives back. It is the one crate of the row that names Temporal's library (`deny.toml`), and takes the kinds that it carries as its own trait, `Work`, so it imports no other crate of the row. [`crates/sdk/AGENTS.md`](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A worker is told Temporal as a server is** (settings §2), by the five rows' variables, and what its code names wins over a variable, which is then not read. It does not start where settings §4 would refuse a server told the same. Held by `each_row_is_read_from_its_variable`, `what_the_code_names_wins_over_the_variable_which_is_then_not_read`, `each_other_row_refuses_a_variable_that_it_does_not_take`, `what_the_code_names_that_its_row_does_not_take_refuses_the_start` and `a_file_where_tls_is_off_refuses_the_start`.
- **Of several refusals the first of the command line's order is given** (command line §5): a variable's, then an argument's, then that no space is named. Held by `each_refusal_of_the_start_comes_in_the_command_line_s_order`, `of_several_refused_variables_the_first_is_said`, `a_file_of_the_code_s_that_is_not_there_refuses_the_start_before_no_address` and `no_address_refuses_the_start_before_no_space`.
- **No refusal repeats a path, or what a variable or an argument holds.** Held by `a_ca_or_an_api_key_file_that_cannot_be_read_is_refused` and `a_variable_that_its_row_does_not_take_refuses_the_start`.
- **A worker that has not reached Temporal tries again until it does or is stopped,** and each try reads its files again. Held by `the_tries_wait_one_second_doubling`, `each_try_reads_the_files_again` and `a_stop_ends_a_worker_that_has_not_connected`. An error of Temporal's worker, once Temporal is reached, ends it and is not tried again; Temporal's library gives the error only once the work in hand has ended. Held by `an_error_of_temporal_s_worker_ends_the_serving_and_is_not_tried_again`, `an_error_of_temporal_s_worker_waits_for_work_in_hand_no_longer_than_its_deadline` and `a_temporal_namespace_that_is_not_held_ends_the_worker`.
- **Temporal's library is named one type for each kind and version carried,** and none that takes any type, so that it fails a job of another type itself (Temporal runner §5). Held by `the_worker_names_one_type_for_each_kind_and_version_that_it_carries` and `a_job_that_temporal_hands_over_is_done_and_its_end_crosses`.
- **The worker tells Temporal its slots, the pace of its heartbeats and no build,** which Temporal would take for the version of a program's code. Held by `temporal_s_worker_is_made_at_the_pace_of_a_beat_and_with_no_grace`.
- **The worker's stop and an attempt's deadline end its work by themselves,** and wait for no cancel of Temporal's library, which delivers none once its polls have ended. Nor does a stopped worker wait for that library's worker longer than five seconds, since a poll of a Temporal that is away may never end. Held by `a_stop_ends_the_work_in_hand_whatever_temporal_s_library_delivers`, `a_stopped_worker_ends_within_five_seconds_though_temporal_is_away` and `an_attempt_past_its_deadline_is_cancelled`.
- **Nothing is given back for a job that cannot be read, nor for work that a stop or its deadline ends:** the attempt ends as one that nobody settles ends (worker §4), and the worker says so. A cancel of Temporal's own ends the work and is answered as a cancel. Held by `a_job_that_cannot_be_read_is_given_nothing_back_and_the_worker_goes_on`, `a_stop_with_work_in_hand_cancels_it_and_gives_nothing_back`, `a_stopped_worker_gives_nothing_back_for_the_work_in_hand` and `a_cancel_of_temporal_s_own_ends_the_work_and_is_raised_as_it_came`.
- **What an attempt gives is read in one place, `src/crossing.rs`,** out of `Work::Body`, from which whoever does the work has withheld each secret's value (worker §2), and it is judged by the runner alone. Held by a reader.
- **A try that fails meets its cause: Temporal's answer by its status's code, a certificate that is not verified, a name that is not found, or no connection;** a status that the library made itself, of what failed on the way or of an answer that is not gRPC's, is no answer. Held by `a_try_that_does_not_reach_temporal_meets_its_cause`, `a_failure_on_the_way_to_a_name_is_no_answer_of_temporal_s` and `an_answer_that_is_not_grpc_s_is_no_answer_of_temporal_s`.
- **What a line says of an attempt is its ids, and of a try, `reach`'s fixed words** (security §4). An error's text of Temporal's library is in `Ended` alone, and in no line. Held by a reader.
- **Only `src/library.rs` calls Temporal's library to connect or to serve;** the rest takes it through `Reaches`, `Temporal`, `Queue` and `Attempt`, for which the tests stand in, and `tests/sdk-temporal/served.rs` holds the library's part on a development server. Held by a reader.
- **A test that is the twin of one of `python/kinegraph/tests/sdk/temporal/` bears its name,** but for those that the head of `src/serving/tests.rs` names. Held by a reader.
- **Change this file in the change that adds a rule of the crate's, or a word.**

## Language

Reads **row** as settings §2 writes one, a setting with its variable, **namespace of kinds** and **Temporal namespace** from the [settings page](../../../docs/spec/settings.md), **met** from [`crates/utils/reach/AGENTS.md`](../../utils/reach/AGENTS.md), and **not in form** from [`crates/sdk/AGENTS.md`](../AGENTS.md): `NotInForm` here is what a `Work` answers of such a job.

Owns:

- **told**, of a worker: what it takes from its variables and from its code of how it reaches Temporal and where it asks for jobs, judged; `NotTold` says why what it is told refuses its start.
- **`Work`**: the trait of a kind and version, as whoever carries it does an attempt at one of its jobs. In small letters, work is the worker page's word, what is done for an attempt (worker §1, §4); and `runs::Work` is the formats' type, the work that an attempt is for.

## Commands

```sh
cargo xtask doctor --install                 # the pinned `temporal`, which `served.rs` starts
cargo test --package kinegraph-sdk-temporal  # what a worker is told, how it reaches Temporal and what it does
```
