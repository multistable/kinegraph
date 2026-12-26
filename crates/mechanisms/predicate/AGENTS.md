`crates/mechanisms/predicate/` is the mechanism of predicates, as the row's map says. The row's hub, [`crates/mechanisms/AGENTS.md`](../AGENTS.md), holds for it too.

## Rules

- **A predicate past a bound that its caller gives is never built:** one deeper is refused as it is built, and so is a pattern of more code points, one that builds to more bytes as the `regex` crate counts what it builds of a pattern, or one that the crate does not read. Held by `a_predicate_is_refused_one_level_past_its_bound`, `a_pattern_is_refused_one_code_point_past_its_bound`, `a_pattern_is_refused_where_it_builds_past_its_bound` and `a_pattern_that_the_regex_crate_does_not_read_is_refused`.
- **A predicate compares a missing subject as null,** and its tests of presence tell the two apart. Held by `a_missing_subject_is_compared_as_null_and_is_not_there`.
- **A predicate's subject is the caller's:** the caller chooses its type and reads its value, and a predicate imports no language that writes one. Held by a reader.
- **Change this file in the change that adds a rule or a word of the predicates'.**

## Language

Owns, in the predicates' sense:

- **predicate**: as the document page states one (§4). Here it is built over subjects of a type that the caller chooses, within its bound.
- **subject**: what a test tests (document §8). Here it is of a type that the caller chooses, whose value the caller reads.
- **test**: of a subject, one of the nineteen operators that test a subject, with what stands beside it, such as `equals 1`. Not an expression's test, nor a test of the code.
- **pattern**: a regular expression as the `regex` crate reads one, found anywhere in a text.
- **unread**, of a pattern: the `regex` crate reads no pattern in its text. Not a schema's unread, a JSONata text's, nor a JSON text's.
- **depth**, of a predicate: a test is 1 deep, and what joins others is one deeper than the deepest of them. Not an expression's depth.

## Commands

```sh
cargo test --package kinegraph-predicate  # the checks of predicates
```
