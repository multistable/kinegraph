`crates/utils/number/` says, by types §2.6, what a double is as a JSON number, and what whole number of 64 bits a JSON number is, and a field read so, and a count from 1 in 32 bits; and it states `MOST_AGREED`, the most of a published number not held in 32 bits. [The utilities' hub](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A double is made a JSON number once, by types §2.6:** whole where it has no fraction and its magnitude is at most 2^53, `-0` as `0`, else the double, and none where it is not finite; the check's parse, `jsonata`'s values, literals and path indexes, and the seconds between two instants of the runs format each read it. Held by `a_double_with_no_fraction_within_2_53_is_a_whole_number`, `a_double_with_a_fraction_or_past_2_53_is_the_double_itself` and `a_double_that_is_not_finite_is_no_json_number`; its five readers, by a reader.
- **A JSON number is read as the whole number that it is once, by types §2.6:** one written whole, or a double of no fraction, is the whole number of 64 bits that it is, with a sign or with none, past 2^53 too, `-0` as `0`; `read_whole` reads a field so, no deeper than the value itself, refuses a number past `MOST_AGREED` (types §2.6), and leaves the field's range and its zero to its type's own reader. The readers of the formats that follow types §2.6, the library's reader of a configuration, and the check, of a document's, a manifest's and a lock file's whole numbers, their versions among them, each read it, and no arithmetic but these rules' enters the crate. Held by `a_whole_number_written_whole_or_with_a_zero_fraction_is_one_whole_number`, `a_double_with_a_fraction_is_no_whole_number`, `a_whole_number_is_read_within_64_bits_past_2_53_too`, `a_field_read_whole_takes_a_zero_fraction_and_leaves_the_rest_to_its_type` and `a_field_read_whole_refuses_a_number_past_the_most`; which readers of the formats read it, and that the stricter refuse it, by `each_reader_reads_a_zero_fraction_as_the_whole_number_or_says_why_it_does_not`; that the check reads it, by a reader.
- **The most of a published number not held in 32 bits is stated once, `MOST_AGREED` (types §2.6),** and each reader takes it from there, never a number of its own. Held, for a stated most past 32 bits, by `every_published_number_but_a_value_states_its_least_and_its_most`; the rest, by a reader.
- **`counted` writes a count from 1 in 32 bits (types §2.6):** itself, or 4,294,967,295 past it or at 0, for a finding, `not_toml` and `invalid_word`. Held by `a_count_past_the_most_or_of_0_is_written_as_the_most`, its callers by a reader.
- **Change this file in the change that adds a rule of the crate's.**

## Commands

```sh
cargo test --package kinegraph-number   # the checks of a double as a JSON number, and of a whole number
```
