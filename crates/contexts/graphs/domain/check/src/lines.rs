// SPDX-License-Identifier: Apache-2.0
//! The line and the column at which a text writes the character at a byte offset, each counted
//! from 1, the column in code points. A line ends at a line feed, at a carriage return and the
//! line feed after it, or at a carriage return alone.

/// Turns the byte offsets of one text into lines and columns, going forward from the last
/// offset asked, so that offsets asked in the order of the text are counted once.
pub(crate) struct Lines<'t> {
    text: &'t str,
    offset: usize,
    line: usize,
    column: usize,
}

impl<'t> Lines<'t> {
    /// Returns a counter at the start of `text`.
    pub(crate) fn new(text: &'t str) -> Self {
        Self {
            text,
            offset: 0,
            line: 1,
            column: 1,
        }
    }

    /// Returns the line and the column of the character at `offset`. An offset before the last
    /// one asked is counted again from the start of the text.
    pub(crate) fn at(&mut self, offset: usize) -> (usize, usize) {
        if offset < self.offset {
            *self = Self::new(self.text);
        }
        let passed = self.text.get(self.offset..offset).unwrap_or_default();
        for (index, character) in passed.char_indices() {
            let next = self.text.as_bytes().get(self.offset + index + 1);
            match character {
                // The line feed after it ends the line.
                '\r' if next == Some(&b'\n') => {}
                '\n' | '\r' => {
                    self.line += 1;
                    self.column = 1;
                }
                _ => self.column += 1,
            }
        }
        self.offset = offset.max(self.offset);
        (self.line, self.column)
    }
}
