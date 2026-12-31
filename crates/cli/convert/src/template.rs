// SPDX-License-Identifier: Apache-2.0
//! A template of the old format: a text with slots, each a path between `{{` and `}}` with any spaces around it (converting §3, the rows on a template), taken apart into its texts and its reads.
//!
//! What stands between `{{` and `}}` and is no path is text like any other, but where it opens with `$`, as a read does: a text that holds such a slot is a template that converting cannot read, and is left as it stood.

use crate::new::quoted;
use crate::path::{Path, path};

/// A part of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    /// Text, as it stands.
    Text(String),
    /// A slot.
    Slot {
        /// What stands between `{{` and the path.
        before: String,
        /// The path, as this format writes it.
        path: Path,
        /// What stands between the path and `}}`.
        after: String,
    },
}

/// What a text is as a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slots {
    /// It holds no slot.
    None,
    /// It holds a slot that opens as a read does and is no path.
    Unread,
    /// It holds slots, each of which reads a path.
    Read(Template),
}

/// A text with one slot or more, taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Template {
    /// Its parts, in their order, no text beside another text and none of them empty.
    parts: Vec<Part>,
}

/// Returns what `text` is as a template: each `}}` closes the `{{` last before it.
pub(crate) fn slots(text: &str) -> Slots {
    let mut parts = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some((opened, closed)) = rest.split_once("}}") {
        rest = closed;
        let slot = opened.rsplit_once("{{").and_then(|(text, inside)| {
            let read = inside.trim();
            let (before, after) = inside.split_once(read)?;
            Some((text, before, read, after))
        });
        match slot.map(|(text, before, read, after)| (text, before, read, path(read), after)) {
            Some((text, before, _, Some(path), after)) => {
                plain.push_str(text);
                if !plain.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut plain)));
                }
                parts.push(Part::Slot {
                    before: before.to_owned(),
                    path,
                    after: after.to_owned(),
                });
            }
            Some((_, _, read, None, _)) if read.starts_with('$') => return Slots::Unread,
            Some(_) | None => {
                plain.push_str(opened);
                plain.push_str("}}");
            }
        }
    }
    if parts.is_empty() {
        return Slots::None;
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        parts.push(Part::Text(plain));
    }
    Slots::Read(Template { parts })
}

impl Template {
    /// Returns whether a slot of the template wrote an index between brackets.
    pub(crate) fn bracketed(&self) -> bool {
        self.parts.iter().any(|part| match part {
            Part::Text(_) => false,
            Part::Slot {
                before: _,
                path,
                after: _,
            } => path.bracketed,
        })
    }

    /// Returns the template's text, each slot's path as this format writes it.
    pub(crate) fn text(&self) -> String {
        let parts = self.parts.iter().map(|part| match part {
            Part::Text(text) => text.clone(),
            Part::Slot {
                before,
                path,
                after,
            } => format!("{{{{{before}{}{after}}}}}", path.text),
        });
        parts.collect()
    }

    /// Returns the text of an expression that joins the template's texts and its reads with `&`, in their order, one read alone to an empty text, so that it gives text (converting §4, `template_joined`).
    pub(crate) fn joined(&self) -> String {
        let parts: Vec<String> = (self.parts.iter())
            .map(|part| match part {
                Part::Text(text) => quoted(text),
                Part::Slot {
                    before: _,
                    path,
                    after: _,
                } => path.text.clone(),
            })
            .collect();
        match parts.as_slice() {
            [read] => format!("\"\" & {read}"),
            _ => parts.join(" & "),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Slots, slots};

    /// A template is taken apart into its texts and its reads, written again as a template and joined as an expression.
    ///
    /// Scenario: a text with a slot after it; a slot alone, and with no spaces; two slots side by side; a text that holds double quotes; a slot whose key is no plain name and one with an index between brackets; braces that hold no read before a slot; and a slot between braces of its own.
    ///
    /// Expected behavior:
    /// - each is written again with its own spaces, its paths as this format writes them;
    /// - each is joined with `&` in its order, each text as JSON writes one, a slot alone to an empty text;
    /// - the one with an index between brackets says so.
    #[test]
    fn a_template_is_taken_apart_and_joined() {
        let cases = [
            (
                "Order {{ $.input.id }}",
                "Order {{ $.input.id }}",
                r#""Order " & $.input.id"#,
            ),
            ("{{ $.input.id }}", "{{ $.input.id }}", r#""" & $.input.id"#),
            ("{{$.input.id}}", "{{$.input.id}}", r#""" & $.input.id"#),
            ("{{ $.a }}{{ $.b }}", "{{ $.a }}{{ $.b }}", "$.a & $.b"),
            (
                "say \"{{ $.a }}\"",
                "say \"{{ $.a }}\"",
                r#""say \"" & $.a & "\"""#,
            ),
            (
                "{{ $.steps.fetch-order.output }}!",
                "{{ $.steps.`fetch-order`.output }}!",
                "$.steps.`fetch-order`.output & \"!\"",
            ),
            ("{{ $.a[0] }}", "{{ $.a[0] }}", r#""" & $.a[0]"#),
            (
                "{{ name }} {{ $.a }}",
                "{{ name }} {{ $.a }}",
                r#""{{ name }} " & $.a"#,
            ),
            ("{{{ $.a }}}", "{{{ $.a }}}", r#""{" & $.a & "}""#),
        ];
        for (old, text, joined) in cases {
            let Slots::Read(template) = slots(old) else {
                panic!("{old} is a template");
            };
            assert_eq!(template.text(), text);
            assert_eq!(template.joined(), joined);
            assert_eq!(template.bracketed(), old.contains('['), "{old}");
        }
    }

    /// A text with no read between braces is no template, and one with a slot that opens as a read does and is no path is one that is not read.
    ///
    /// Scenario: a text with no braces, one with braces around a name, one whose braces do not close; and slots that hold `$.a + 1`, `$` and `$.a[` between them.
    ///
    /// Expected behavior:
    /// - the first three are no template;
    /// - the last three are not read.
    #[test]
    fn a_text_with_no_read_is_no_template() {
        for text in ["Refund an order.", "{{ name }}", "{{ $.a"] {
            assert_eq!(slots(text), Slots::None, "{text}");
        }
        for text in ["{{ $.a + 1 }}", "{{ $ }}", "{{ $.a }} {{ $.a[ }}"] {
            assert_eq!(slots(text), Slots::Unread, "{text}");
        }
    }
}
