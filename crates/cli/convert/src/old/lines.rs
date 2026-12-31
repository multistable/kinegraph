// SPDX-License-Identifier: Apache-2.0
//! The line and the column at which a text writes the character at a byte offset, each counted from 1, the column in code points. A line ends at a line feed, at a carriage return and the line feed after it, or at a carriage return alone (types §3).

use std::num::NonZeroU32;

use number::counted;

/// The lines of one text, each by the byte at which it starts.
pub(super) struct Lines<'t> {
    /// The text.
    text: &'t str,
    /// The byte at which each line starts, in their order.
    starts: Vec<usize>,
}

impl<'t> Lines<'t> {
    /// Returns the lines of `text`.
    pub(super) fn new(text: &'t str) -> Self {
        let bytes = text.as_bytes();
        let ends = (bytes.iter().enumerate()).filter(|(index, byte)| match byte {
            b'\n' => true,
            b'\r' => bytes.get(index + 1) != Some(&b'\n'),
            _ => false,
        });
        let starts = std::iter::once(0)
            .chain(ends.map(|(index, _)| index + 1))
            .collect();
        Self { text, starts }
    }

    /// Returns the line and the column of the character at `offset`.
    pub(super) fn at(&self, offset: usize) -> (NonZeroU32, NonZeroU32) {
        let line = self.starts.partition_point(|start| *start <= offset);
        let start = self.starts.get(line.saturating_sub(1)).copied();
        let before = self.text.get(start.unwrap_or_default()..offset);
        let column = before.map_or(0, |before| before.chars().count());
        (counted(line), counted(column + 1))
    }
}
