`conformance/` holds the recorded answers of the engine that kinegraph replaces, against which this engine is held to law L14 of `docs/spec/foundations.md`: the same observations, apart from the differences that are listed with their reasons. Its one check is the referee, `tools/replay`, whose crate stands in the Rust workspace. The root hub holds for it too.

## Rules

- **Every line of a vector file is a case, or a finding at its line:** one object of ASCII JSON in the form that the head of `tools/replay/src/case.rs` gives, of the file's set, and in its file once. A file of `vectors/` that is no set's is refused too, since none of its cases would be read. Held by `a_line_that_is_no_json_is_refused_at_its_line`, `json_that_is_no_case_is_refused_at_its_line`, `an_id_out_of_its_form_is_refused_at_its_line`, `an_answer_out_of_its_form_is_refused_at_its_line`, `a_file_that_is_not_utf_8_is_refused_at_its_line`, `a_case_out_of_its_set_or_twice_is_refused` and `what_no_case_could_be_read_from_is_refused`.
- **A case that may never leave the repository it was recorded in does not stand here:** its line is taken out, and it is replayed where it was recorded. Held by `a_case_that_may_not_leave_its_repository_is_refused`.
- **A case is never written or changed by hand.** A change that adds or replaces vector files says that they are the export of the recorded answers, and changes nothing else in them. Held by a reader.
- **The folder holds its three lists,** `passed.txt`, `differences.toml` and `closed.toml`, even where they are empty. Held by `a_folder_that_lacks_a_list_is_refused`.
- **A case is open until its slot is filled,** and an open case is asked of nothing and judged neither way. No slot is filled: the check replays no case. Held by `cases_of_the_recorded_form_are_read_and_open`.
- **Change this file in the change that adds a list, or a rule of the folder.**

## Map

- `vectors/`: the cases, a file for each set that holds any, named `<number>-<set>.jsonl`: `1-documents`, `2-normalised`, `3-expressions`, `4-bindings`, `5-decisions`, `6-simulations`, `7-runs`, `8-commands`, `9-records` and `10-answers`.
- `passed.txt`: the id of each case that this engine answers as recorded, a line each.
- `differences.toml`: each case that this engine answers otherwise on purpose, and why.
- `closed.toml`: each row of the recorded lists of capabilities and explanations that a change closes, and what holds it.

## Language

Owns:

- **case**: one question that the engine which kinegraph replaces was asked, with what it answered: a line of a vector file. Its id is `<set>/<call>/<digest>`, the digest made from the question alone.
- **set**: the cases of one kind of question, from 1, documents, to 10, answers, a vector file each.
- **call**: what the engine that kinegraph replaces was asked, by name: a case's member `call`, and the middle of its id. Not graphs' call, a node that runs another workflow.
- **slot**: what asks this engine the cases of one call of one set. Not graphs' slot, a path between `{{` and `}}` in a template.
- **open**: of a case whose slot is not filled.

Uses **finding** as the root hub gives it.

## Commands

```sh
cargo xtask verify --member conformance  # the referee over this folder
cargo run --package replay -- check conformance  # the same, with what it read on standard error
cargo test --package replay  # the referee's tests
```
