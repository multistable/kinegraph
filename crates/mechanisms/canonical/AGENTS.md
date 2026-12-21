`crates/mechanisms/canonical/` is the mechanism of RFC 8785's canonical form: a JSON value's form as bytes, a text's and a whole number's as text, and a list's made from its items' forms; and the only place that names the package that writes them. [`crates/mechanisms/AGENTS.md`](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A value has one canonical form, as RFC 8785 writes it, and a canonical form read back is written the same:** a number is written as the double nearest to it, so `1` and `1.0` are written alike and a whole number past 2^53 as that double. Held by `the_sample_of_the_rfc_is_written_as_its_bytes`, `each_double_of_appendix_b_is_written_as_its_row_says`, `keys_are_ordered_by_utf_16_code_units_and_not_by_code_points`, `a_whole_number_past_2_53_is_written_as_the_nearest_double` and `a_canonical_form_read_back_is_written_the_same`.
- **A list's form is made of its items' forms, and a text's and a whole number's are those that `canonical` writes:** `list` writes `[`, the forms given with `,` between them, and `]`, and checks none of them, so each must be a canonical form; `text` and `whole` give their forms with no error. Held by `a_list_s_form_is_made_of_its_items_forms`, `a_text_s_form_is_the_form_of_the_text_as_a_value` and `a_whole_number_s_form_is_its_digits`.
- **Change this file in the change that adds a rule of the crate's own, or a word to its language.**

## Language

Owns, in RFC 8785's sense:

- **canonical form**: the one written form of a JSON value, as RFC 8785 gives it: the sense of document §1, said of any value.
- **unwritten**: why a value has no canonical form: it holds a number that no finite double holds.

## Commands

```sh
cargo test --package kinegraph-canonical  # the checks of the canonical form
```
