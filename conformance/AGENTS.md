`conformance/` holds the recorded answers of the engine that kinegraph replaces, against which this engine is held to law L14 of `docs/spec/foundations.md`: the same observations, apart from the differences that are listed with their reasons. Its one check is the referee, `tools/replay`, whose crate stands in the Rust workspace. The root hub holds for it too.

## Rules

- **Every line of a vector file is a case, or a finding at its line:** one object of ASCII JSON in the form that the head of `tools/replay/src/case.rs` gives, of the file's set, and in its file once. A file of `vectors/` that is no set's is refused too, since none of its cases would be read. Held by `a_line_that_is_no_json_is_refused_at_its_line`, `json_that_is_no_case_is_refused_at_its_line`, `an_id_out_of_its_form_is_refused_at_its_line`, `an_answer_out_of_its_form_is_refused_at_its_line`, `a_file_that_is_not_utf_8_is_refused_at_its_line`, `a_case_out_of_its_set_or_twice_is_refused` and `what_no_case_could_be_read_from_is_refused`.
- **A case that may never leave the repository it was recorded in does not stand here:** its line is taken out, and it is replayed where it was recorded. Held by `a_case_that_may_not_leave_its_repository_is_refused`.
- **A case is never written or changed by hand:** its id is the one that its question gives, so a question changed after it was recorded is refused. A change that adds or replaces vector files says that they are the export of the recorded answers. The id: held by `the_id_is_the_one_that_the_question_gives` and `a_question_changed_by_hand_is_refused_by_its_id`. The rest, a case's set among it, since the digest does not cover the set: held by a reader.
- **The folder holds its three lists,** `passed.txt`, `differences.toml` and `closed.toml`, even where they are empty. Held by `a_folder_that_lacks_a_list_is_refused`.
- **A case is open until its slot is filled,** and an open case is judged neither way. A slot is filled by an arm of `engine` in `tools/replay/src/slots.rs`, in the change that makes this engine answer its call. Held by `cases_of_the_recorded_form_are_read_and_open`.
- **A case is equal where its slot's answer is the recorded one, as the line writes it:** a number keeps its text, an object its keys' order, a refusal is its error and never its wording, and what JSON cannot say is compared too. A set and pairs stand in no order. The recording alone says what is not compared: an instant or a span that it marks as the run's own is read nowhere, though the answer must hold there what JSON writes as the recorded one was; an id that a run drew is numbered, and the members of a set are ranked, as `tools/replay/src/settle.rs` says, which also says where a marked instant is read after all, as a member's name and in ranking the members of a set that tie, and where a set keeps the answer's order: where its members differ only in ids met in no place outside every set, or only where a span is marked in one of them, which none of the 14,052 recorded sets and pairs did, and where they are spans, which none of the 134 recorded spans was, when they were counted, on 20 December 2026. Held by the tests of `tools/replay/tests/replay/comparing.rs` and `tools/replay/tests/replay/orders.rs`.
- **`passed.txt` only grows:** it holds each equal case, in order, once, and an id leaves it only with its case. Held by the tests of `tools/replay/tests/replay/passing.rs`.
- **An unequal case is named in `differences.toml`, with the reason,** and an entry explains at least one unequal case and names no equal one. Held by the tests of `tools/replay/tests/replay/differing.rs`.
- **Every line of a recorded list is a row of its kinds, or a finding at its line,** in the form that the head of `tools/replay/src/rows.rs` gives, in order, each id once. A row whose name is an address or a title in the repository it was recorded in holds no name. A file of `lists/` that is neither list is refused too, since no row of it would be read. Held by the tests of `tools/replay/tests/replay/listing.rs`.
- **A row is open until an entry of `closed.toml` names what holds it,** once, by its kind and its id, as the head of `tools/replay/src/lists/closed.rs` says: a file of the repository, not a link, or a heading of a page, a line that opens with one to six `#` and a space, outside a fence; a fence opens at a line whose first marks, after its indentation, are three or more backticks or tildes, and closes at a line that, after its indentation, opens with a run of at least as many of the same mark, and holds nothing after that run but white space; a test, by its name, in Rust or in Python, where a test is found by its lines: a line `#[test]`, or one of an attribute that ends in `::test]`, with a trailing `//` comment cut, and the next line that opens with `fn`, after `pub`, `pub(…)`, `async`, `unsafe` or `const`, which ends the mark whether or not a name can be read from it; or a line `def test_…` or `async def test_…` in a file `test_*.py`. A comment or a string that spans lines is read as code; or, for an explanation alone, the reason it was dropped. No row is held by a TypeScript test yet: that form is added in the change whose row needs one. Held by the tests of `tools/replay/tests/replay/closing.rs` and `tools/replay/tests/replay/holding.rs`.
- **`parity.toml` and `explanations.toml` are written by `write` alone,** of each list that stands and of `closed.toml`, and while a list or `closed.toml` is out of its form `write` writes nothing. Held by `a_table_written_by_hand_is_refused` and `nothing_is_written_while_a_list_or_closed_is_out_of_its_form`.
- **Change this file in the change that adds a list, or a rule of the folder.**

## Map

- `vectors/`: the cases, a file for each set that holds any, named `<number>-<set>.jsonl`: `1-documents`, `2-normalised`, `3-expressions`, `4-bindings`, `5-decisions`, `6-simulations`, `7-runs`, `8-commands`, `9-records` and `10-answers`.
- `passed.txt`: the id of each equal case, a line each, in order.
- `differences.toml`: each unequal case, by its id, in a table `[[difference]]` that gives the reason in `why`.
- `closed.toml`: the entries, each a table `[[closed]]` that names rows of the recorded lists that a change closes, by their kind in `kind` and their ids in `ids`, and their holder in one of `file` (with `section` or none), `test` and `dropped`.
- `lists/`: the recorded lists, `capabilities.jsonl` and `explanations.jsonl`, which the export writes.
- `parity.toml` and `explanations.toml`: the table of each list, which says what holds each closed row; a row without a holder is open.
- `README.md`: a note for a reader of the cases: how a case is recorded, and what in one is sample data.

## Language

Owns:

- **case**: one question that the engine which kinegraph replaces was asked, with what it answered: a line of a vector file. Its id is `<set>/<call>/<digest>`, the digest made from the question alone.
- **set**: the cases of one sort of question, from 1, documents, to 10, answers, a vector file each.
- **call**: what the engine that kinegraph replaces was asked, by name: a case's member `call`, and the middle of its id. Not graphs' call, a node that runs another workflow.
- **slot**: what asks this engine the cases of one call of one set. Not graphs' slot, a path between `{{` and `}}` in a template.
- **row**: one thing that the engine which kinegraph replaces can do, or that explains it: a line of a recorded list. Its key is its kind and its id. Not the workspace's row, a folder of `crates/`.
- **kind**: what a row is, one word of its list's, its member `row`; the one sense of the word here. Not graphs' kind of node.
- **entry**: a table of `closed.toml`, or of `differences.toml`.
- **holder**: what holds a closed row: a file of the repository or a section of a page, a test, or, for an explanation, the reason it was dropped.
- **open**: not yet held: of a case whose slot is not filled, or of a row that `closed.toml` does not close.
- **equal**: of a case that this engine answers as recorded; **unequal**, of one that it answers otherwise.
- **type**: what JSON cannot say of a value, as a case's `types` names it at its place. Not graphs' type, of what a value may be in a document.

Uses **finding** as the root hub gives it, and **difference** as `docs/spec/rehearsals.md` does: an entry of `differences.toml` lists one that is meant.

## Commands

```sh
cargo xtask verify --member conformance  # the referee over this folder
cargo run --package replay -- check conformance  # the same, with what it read on standard error
cargo run --package replay -- write conformance  # adds each equal case to passed.txt, and writes the tables
cargo test --package replay  # the referee's tests
```
