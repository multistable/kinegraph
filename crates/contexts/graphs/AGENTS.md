`crates/contexts/graphs/` is the context graphs: what a workflow's document says, and whether it is right. Its page is [`docs/spec/graphs.md`](../../../docs/spec/graphs.md). The hubs above it hold for it too.

## Rules

- **graphs uses access alone,** to know in which space a document is checked. Held by the check `map`.
- **The check opens no file:** it is given a file's text and the file's name, and a text that is no file's is given with no name. Held by a reader.
- **A file is JSON as RFC 8259 writes it, and no more,** each allowance of the parser refused in a sentence of ours, and every kind of the parser's errors matched by its name, so that a kind that a later parser adds stops the build. Held by `each_allowance_beyond_json_is_refused_where_it_is_written`, `half_of_a_surrogate_pair_alone_is_not_json` and `a_text_with_no_value_is_refused`; that every kind is matched, by `clippy/wildcard_enum_match_arm`.
- **How deep a file nests is judged before anything of it is parsed:** past 256 levels it is refused at the bracket that opens the 257th, however deep it goes, so the parser's own bound of 512 is never met (bounds §1, B2). Held by `a_file_nested_as_deep_as_the_bound_is_parsed`, `a_file_nested_one_level_past_the_bound_is_refused_where_that_level_opens`, `a_file_nested_past_the_parser_s_own_bound_is_refused_alike` and `a_bracket_inside_a_text_opens_no_level`.
- **A number is the double nearest to it, and one that no finite double holds is a finding where it is written** (types §2.6, document §7). Held by `a_number_is_the_double_nearest_to_it` and `a_number_that_no_double_holds_is_refused_where_it_is_written`.
- **An object names each key once,** its keys compared once their escapes are read: each key named again is a finding at that key (document §7). Held by `a_key_named_a_second_time_is_refused_at_the_second`, `each_key_named_again_is_a_finding_in_the_order_of_the_text` and `keys_that_differ_only_in_escapes_are_one_key`.
- **A finding is where the text writes what it is of:** a member of an object at its key, any other value where it starts, its line and column each from 1, the column in code points, and a line ended by a line feed, a carriage return and a line feed, or a carriage return alone (types §3). Findings stand in the order of the text, each where it is written. Held by `a_column_counts_code_points`, `a_line_ends_at_each_of_the_three_breaks`, `a_member_is_at_its_key_and_an_item_where_it_starts` and `a_text_that_is_no_file_s_is_located_nowhere`.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/check`: the check, as far as a file's text: the text parsed as strict JSON into one value, with where each value in it is written, or refused with findings.

## Language

Owns, as its page defines them, the words of [`docs/spec/graphs.md`](../../../docs/spec/graphs.md)'s `## Language`, **check** and **finding** among them.

Reads from below: a space and a principal from access. What it never says, and what it says at a boundary instead, are its page's.
