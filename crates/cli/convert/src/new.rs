// SPDX-License-Identifier: Apache-2.0
//! The new file: a tree of JSON values, each with the lines of the old file that it came from, and the text that writes it, with the old line of each of its own (converting §2, `lines`).
//!
//! The text is written in one way, so that the same tree gives the same bytes (converting §7, G2): two spaces for each level, each member and each item on lines of its own, an empty object and an empty list on one, and a line feed at the end. A number is written by the text that the old file writes it with.

use crate::old::{Json, Old};

/// The line of a value that came from none of the old file's.
pub(crate) const NONE: u32 = 0;

/// A value of the new file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct New {
    /// The line of the old file that the value came from, and [`NONE`] where it came from none.
    line: u32,
    /// The line of the old file that the value's end came from, and [`NONE`] where it came from none.
    end: u32,
    /// The value.
    json: Written,
}

/// A JSON value as the new file writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Written {
    /// A value that nothing stands in, by its text.
    Bare(String),
    /// A list.
    List(Vec<New>),
    /// An object, its members in their order, no key of them twice.
    Object(Vec<(String, New)>),
}

/// The lines of the old file from which a value came: of its start, and of its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Origin {
    /// The line of its start.
    line: u32,
    /// The line of its end.
    end: u32,
}

impl Origin {
    /// What came from no line of the old file.
    pub(crate) const NOTHING: Self = Self {
        line: NONE,
        end: NONE,
    };

    /// Returns the lines of `old`.
    pub(crate) fn of(old: &Old) -> Self {
        Self {
            line: old.line.get(),
            end: old.end.get(),
        }
    }
}

impl New {
    /// Returns `old` as it stands.
    pub(crate) fn stood(old: &Old) -> Self {
        let from = Origin::of(old);
        match &old.json {
            Json::Null => Self::bare("null".to_owned(), from),
            Json::Bool(value) => Self::bare(value.to_string(), from),
            Json::Number(text) => Self::bare(text.clone(), from),
            Json::Text(text) => Self::text(text, from),
            Json::List(items) => Self::list(items.iter().map(Self::stood).collect(), from),
            Json::Object(members) => {
                let members = members.iter();
                let members = members.map(|(key, value)| (key.clone(), Self::stood(value)));
                Self::object(members.collect(), from)
            }
        }
    }

    /// Returns the value that `text` writes, a number or a word of JSON, from `from`.
    pub(crate) fn bare(text: String, from: Origin) -> Self {
        Self {
            line: from.line,
            end: from.end,
            json: Written::Bare(text),
        }
    }

    /// Returns the text `text`, from `from`.
    pub(crate) fn text(text: &str, from: Origin) -> Self {
        Self::bare(quoted(text), from)
    }

    /// Returns the list of `items`, from `from`.
    pub(crate) fn list(items: Vec<Self>, from: Origin) -> Self {
        Self {
            line: from.line,
            end: from.end,
            json: Written::List(items),
        }
    }

    /// Returns the object of `members`, no key of which stands twice, from `from`.
    pub(crate) fn object(members: Vec<(String, Self)>, from: Origin) -> Self {
        Self {
            line: from.line,
            end: from.end,
            json: Written::Object(members),
        }
    }

    /// Returns the expression of `text`, `{"$expr": …}` (document §4), from `from`.
    pub(crate) fn expression(text: &str, from: Origin) -> Self {
        let text = Self::text(text, from);
        Self::object(vec![("$expr".to_owned(), text)], from)
    }

    /// Returns the text of the file that holds the value, and, for each of its lines, in their order, the line of the old file that it came from, and 0 for one that came from none.
    pub(crate) fn file(&self) -> (String, Vec<u32>) {
        let mut writer = Writer::default();
        writer.value(self);
        writer.ended(self.last());
        (writer.text, writer.lines)
    }

    /// Returns the old line of the last line that writes the value: that of its end where it stands on several, and otherwise its own.
    fn last(&self) -> u32 {
        match &self.json {
            Written::Bare(_) => self.line,
            Written::List(items) if items.is_empty() => self.line,
            Written::Object(members) if members.is_empty() => self.line,
            Written::List(_) | Written::Object(_) => self.end,
        }
    }
}

/// Returns `text` as JSON writes a text, with double quotes around it.
pub(crate) fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// The text of a file as it is written, with the old line of each line that has ended.
#[derive(Default)]
struct Writer {
    /// The text.
    text: String,
    /// The old line of each line that has ended.
    lines: Vec<u32>,
    /// How many levels the text stands in.
    depth: usize,
}

impl Writer {
    /// Writes `value` on the line that is being written, and leaves its last line open.
    fn value(&mut self, value: &New) {
        match &value.json {
            Written::Bare(text) => self.text.push_str(text),
            Written::List(items) if items.is_empty() => self.text.push_str("[]"),
            Written::Object(members) if members.is_empty() => self.text.push_str("{}"),
            Written::List(items) => {
                let items = items.iter().map(|item| (String::new(), item));
                self.within(['[', ']'], items, value.line);
            }
            Written::Object(members) => {
                let members = members.iter();
                let members = members.map(|(key, member)| (format!("{}: ", quoted(key)), member));
                self.within(['{', '}'], members, value.line);
            }
        }
    }

    /// Writes `parts`, each a value with what stands before it, between the two marks, each part on lines of its own; the line of the first mark came from `line`, and that of the second stays open.
    fn within<'n>(
        &mut self,
        [open, close]: [char; 2],
        parts: impl ExactSizeIterator<Item = (String, &'n New)>,
        line: u32,
    ) {
        self.text.push(open);
        self.ended(line);
        self.depth += 1;
        let last = parts.len();
        for (index, (before, part)) in parts.enumerate() {
            self.indent();
            self.text.push_str(&before);
            self.value(part);
            if index + 1 < last {
                self.text.push(',');
            }
            self.ended(part.last());
        }
        self.depth -= 1;
        self.indent();
        self.text.push(close);
    }

    /// Ends the line that is being written, which came from `line`.
    fn ended(&mut self, line: u32) {
        self.text.push('\n');
        self.lines.push(line);
    }

    /// Writes the spaces of the level that the text stands in.
    fn indent(&mut self) {
        self.text.extend(std::iter::repeat_n("  ", self.depth));
    }
}
