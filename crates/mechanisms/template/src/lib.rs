// SPDX-License-Identifier: Apache-2.0
//! Templates: a text with slots, taken apart into its texts and its slots, in their order.
//!
//! A text is read from its start. Every `{{` opens a slot, and the first `}}` after it closes
//! it; what stands between the two, without the white space around it, is the slot's text. So a
//! `}}` with no `{{` before it is text like any other, a `{{` inside a slot is the slot's text,
//! and no text of a template holds `{{`. A text that opens a slot and never closes it is
//! refused, whole.
//!
//! What a slot's text says is the caller's to read: the mechanism takes any, an empty one among
//! them, and a caller that reads each into a value of its own keeps the parts as a [`Part`] of
//! that value.

/// What opens a slot.
const OPENS: &str = "{{";

/// What closes a slot.
const CLOSES: &str = "}}";

/// A part of a template: a text, or a slot, which holds `S`, the slot's text or what the caller
/// read of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part<S> {
    /// A text, as it stands, and never an empty one.
    Text(String),
    /// A slot.
    Slot(S),
}

/// Why a text is no template: it opens a slot and never closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unclosed {
    /// How many code points stand in the text before the `{{` that opens the slot.
    pub at: usize,
}

/// Returns the parts of `text`, in their order, no text beside another text; or `None` where it
/// has no slot, since it holds no `{{`.
///
/// # Errors
///
/// Returns [`Unclosed`] where `text` opens a slot and never closes it.
///
/// # Examples
///
/// ```
/// use kinegraph_template::{Part, Unclosed, parts};
///
/// let greeting = [Part::Text("Hello, ".to_owned()), Part::Slot("name"), Part::Text("!".to_owned())];
/// assert_eq!(parts("Hello, {{ name }}!"), Ok(Some(greeting.into())));
/// assert_eq!(parts("Hello!"), Ok(None));
/// assert_eq!(parts("Hello, {{ name"), Err(Unclosed { at: 7 }));
/// ```
pub fn parts(text: &str) -> Result<Option<Vec<Part<&str>>>, Unclosed> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some((before, opened)) = rest.split_once(OPENS) {
        let Some((slot, after)) = opened.split_once(CLOSES) else {
            let from_the_slot = OPENS.len() + opened.chars().count();
            return Err(Unclosed {
                at: text.chars().count() - from_the_slot,
            });
        };
        push_text(&mut parts, before);
        parts.push(Part::Slot(slot.trim()));
        rest = after;
    }
    if parts.is_empty() {
        return Ok(None);
    }
    push_text(&mut parts, rest);
    Ok(Some(parts))
}

/// Adds `text` to `parts` where it is not empty.
fn push_text(parts: &mut Vec<Part<&str>>, text: &str) {
    if !text.is_empty() {
        parts.push(Part::Text(text.to_owned()));
    }
}
