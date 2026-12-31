`crates/mechanisms/template/` is the mechanism of templates: a text with slots, taken apart into its texts and its slots. The row's hub, [`crates/mechanisms/AGENTS.md`](../AGENTS.md), holds for it too.

## Rules

- **Every `{{` opens a slot, and the first `}}` after it closes it;** a `}}` with no `{{` before it is text, and the parts stand in the order of the text, no text empty and none beside another. Held by `a_text_is_taken_apart_into_its_texts_and_its_slots` and `a_text_made_from_parts_is_taken_apart_into_them`.
- **A text with no slot is told apart from a template by what `parts` returns,** which is `None`, so no caller looks for `{{`. Held by `a_text_is_taken_apart_into_its_texts_and_its_slots`.
- **A text that opens a slot and never closes it is refused whole.** Held by `a_slot_that_is_never_closed_is_refused_where_it_opens`.
- **A slot's text is the caller's to read,** an empty one among them: a template imports no language that writes one. Held by a reader.
- **Change this file in the change that adds a rule or a word of the templates'.**

## Language

Owns, in the templates' sense:

- **template**: a text with one slot or more.
- **slot**: what stands between `{{` and `}}` in a template, without the white space around it.
- **part**, of a template: a text or a slot of it, in its place.
- **unclosed**: why a text is no template though it holds `{{`: no `}}` stands after one.

## Commands

```sh
cargo test --package kinegraph-template  # the checks of templates
```
