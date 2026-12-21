`crates/contexts/graphs/` is the context graphs: what a workflow's document says, and whether it is right. Its page is [`docs/spec/graphs.md`](../../../docs/spec/graphs.md). The hubs above it hold for it too.

## Rules

- **graphs uses access alone,** to know in which space a document is checked. Held by the check `map`.
- **The check opens no file:** it is given a file's text and the file's name, and a text that is no file's is given with no name. Held by a reader.
- **A file is JSON as RFC 8259 writes it, and no more,** as `serde_json`'s reader finds it, but for a key named twice. One pass over its bytes, before the parse, refuses a control character in a text, and outside one any white space but JSON's four and any character beyond ASCII. Each allowance of the parser is refused, and each kind of its errors told in a sentence of ours that is true of every text where the parser stops so, each kind matched by its name, so that a kind that a later parser adds stops the build. Held by `the_check_finds_a_text_json_where_serde_json_does`, `a_control_character_in_a_text_is_refused_where_it_stands`, `outside_a_text_only_json_s_white_space_and_ascii_stand`, `each_allowance_beyond_json_is_refused_where_it_is_written`, `what_stands_out_of_its_place_is_told_as_it_stands`, `each_other_kind_of_error_is_told_in_its_own_sentence`, `half_of_a_surrogate_pair_alone_is_not_json` and `a_text_with_no_value_is_refused`; that every kind is matched, by `clippy/wildcard_enum_match_arm`.
- **How deep a file nests is judged in the same pass:** a file that opens more than 256 brackets and braces outside its texts before it closes them is refused at the one that opens the 257th level, however deep it goes, so the parser's own bound of 512 is never met (bounds §1, B2). Held by `a_file_nested_as_deep_as_the_bound_is_parsed`, `a_file_of_members_nested_as_deep_as_the_bound_is_parsed`, `a_file_nested_one_level_past_the_bound_is_refused_where_that_level_opens`, `a_file_nested_past_the_parser_s_own_bound_is_refused_alike`, `a_closed_level_is_counted_no_more` and `a_bracket_inside_a_text_opens_no_level`.
- **A text that is not JSON, or nests too deep, has one finding, which says why, and is not parsed further; only a text that is JSON has one for each thing wrong in it.** Held by `each_allowance_beyond_json_is_refused_where_it_is_written`, `a_control_character_in_a_text_is_refused_where_it_stands` and `a_file_nested_one_level_past_the_bound_is_refused_where_that_level_opens`, each of which asks for one finding, and by `findings_stand_by_line_then_column_then_message`.
- **A number is the double nearest to it, and one that no finite double holds is a finding where it is written** (types §2.6, document §7). Held by `a_number_is_the_double_nearest_to_it` and `a_value_that_serde_json_writes_is_parsed_back_into_itself`; the finding by `a_number_that_no_double_holds_is_refused_where_it_is_written` and `a_member_whose_number_no_double_holds_is_refused_at_its_key`.
- **An object names each key once,** its keys compared once their escapes are read: each key named again is a finding at that key (document §7). Held by `a_key_named_a_second_time_is_refused_at_the_second`, `each_key_named_again_is_a_finding_in_the_order_of_the_text` and `keys_that_differ_only_in_escapes_are_one_key`.
- **A finding is where the text writes what it is of:** a member of an object at its key, any other value where it starts, its line and column each from 1, the column in code points, and a line ended by a line feed, a carriage return and a line feed, or a carriage return alone (types §3). Held by `a_column_counts_code_points`, `a_line_ends_at_each_of_the_three_breaks`, `a_member_is_at_its_key_and_an_item_where_it_starts`, `a_member_whose_number_no_double_holds_is_refused_at_its_key`, `a_finding_s_pointer_escapes_its_key` and `a_text_that_is_no_file_s_is_located_nowhere`.
- **Findings stand by line, then by column, then by message as text** (types §3). Held by `findings_stand_by_line_then_column_then_message`, `each_key_named_again_is_a_finding_in_the_order_of_the_text` and `a_number_that_no_double_holds_is_refused_where_it_is_written`.
- **What the check keeps grows as the text does:** where each value is written is a tree beside the value, and a pointer is made only for a finding. Held by `a_long_key_over_many_items_is_parsed_and_located`.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/check`: the check, as far as a file's text: the text parsed as strict JSON into one value, with where each value in it is written, or refused with findings.

## Language

Owns, as its page defines them, the words of [`docs/spec/graphs.md`](../../../docs/spec/graphs.md)'s `## Language`, **check** and **finding** among them.

Reads from below: a space and a principal from access. What it never says, and what it says at a boundary instead, are its page's.
