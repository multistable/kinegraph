`crates/utils/reach/` is what a program is told of what it reaches, and how it tries again until it has reached it: the forms of a host's name, a port, and a host and a port; what a refusal says that a text, a boolean and a path are; what the path of a file names; and, in `src/temporal.rs`, the tries to reach Temporal (Temporal runner §1). [The utilities' hub](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **Each form, each number and each sentence here is stated once,** and whoever is told such a thing, the settings, the Temporal runner or a worker for it, reads it here. Held by a reader.
- **A host that ends in a number, as the URL standard reads one, is taken with a port only as an IPv4 address of four decimal parts,** since no URL can be written of another, or it would name another host; the rest of the form is settings §7's. Held by `a_host_and_port_at_the_edge_of_its_form_is_taken` and `a_host_that_ends_in_a_number_is_taken_with_a_port_only_as_an_ipv4_address`.
- **What a path is is asked before anything is opened,** the folder that the program was started in only for a relative one, and why a path is no file never repeats it. Held, of the order, by `a_socket_is_not_a_file_whatever_the_system_says_of_opening_it`; of what a path names, and that the words never repeat it, by `a_path_names_a_file_that_is_read_nothing_or_what_is_no_file`; and of the folder, by `a_relative_path_is_read_from_the_folder_which_is_asked_for_only_then`.
- **The wait between two tries to reach Temporal doubles from one second up to a minute, and an API key is handed over as its file holds it,** the line's ends that close it taken off, and refused where nothing is left or a request's header may not hold it. Held by `each_wait_between_tries_doubles_from_one_second_up_to_a_minute`, `a_key_s_file_that_holds_no_text_hands_no_key_over`, `a_key_that_no_header_may_hold_is_refused` and `a_key_that_holds_a_space_and_a_tab_is_handed_over_as_it_is`; the first wait, by `the_tries_wait_on_the_server_s_clock_one_second_doubling` of the Temporal runner and `the_tries_wait_one_second_doubling` of the worker's library for it; and the limit of one try, by `a_try_that_is_not_answered_is_given_up_at_the_limit` of both.
- **What a try to reach Temporal met is said in fixed words,** which hold no path, no address, nothing of a file, nothing of the system's or the library's, and of Temporal's answer its status's code alone (security §4). Held by `each_failure_that_a_try_meets_is_said_in_its_fixed_sentence`; of a key that Temporal refuses, by `a_key_that_temporal_refuses_is_said_by_the_status_s_code_alone` of the Temporal runner and of the worker's library for it; of a file, by `a_file_that_cannot_be_read_is_said_without_its_path_or_the_system_s_words`; and of a Temporal that is not reached, by `a_start_taken_while_temporal_is_away_runs_once_temporal_is_back` of the Temporal runner too.
- **A certificate that is not verified is told by rustls's own error among the causes of a failure, never by words.** Held by `a_certificate_that_is_refused_is_told_by_the_type_of_its_error`; whoever names Temporal's library tells by its error whether Temporal answered, and by a look-up of its own whether a name is found.
- **It makes no refusal and no line of a log: it gives words that a caller puts in its own,** what a host and a port, a text, a boolean and a path are, why a path is no file, and what a try met. It names no setting, no variable and no type of Temporal's library, connects to nothing, waits for nothing and logs nothing. Held by a reader.
- **Change this file in the change that adds a rule of the crate's.**

## Language

Owns:

- **probed**, of a path: what it names, as a start asks before it takes it: a file that can be read, nothing, a relative path with no folder to read it from, or what it cannot read as a file, and why. Not the probe that asks a server whether it lives or is ready.
- **met**, of a try to reach Temporal: why it failed, in fixed words.

## Commands

```sh
cargo test --package kinegraph-reach  # the forms, the probe and the tries
```
