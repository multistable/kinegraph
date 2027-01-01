// SPDX-License-Identifier: Apache-2.0
//! A value's bound, as bounds §1 states it, and the words by which whoever holds a value to it says what was expected: stated once, for each point at which a value enters (types §2.5) and for each call whose body carries one.

/// The most bytes that a value takes, counted in its canonical form (bounds §1). With [`VALUE_DEEPEST`], it is a value's bound, stated once, for each point at which a value enters (types §2.5), for a label's text and for a deployment's evidence.
pub const VALUE_MOST_BYTES: usize = 1_048_576;

/// The deepest that a value nests, an object or a list being one deeper than the deepest value that it holds (bounds §1).
pub const VALUE_DEEPEST: usize = 128;

/// One of the two parts of a value's bound (bounds §1), as what a value that is past it does not pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueBound {
    /// How deep the value nests: [`VALUE_DEEPEST`] at most.
    Depth,
    /// How many bytes its canonical form takes: [`VALUE_MOST_BYTES`] at most.
    Size,
}

impl ValueBound {
    /// Returns what was expected of a value that is past this part of the bound, in the one text that says it wherever a value is held to the bound. It is for a person, as every `expected` is (errors §1).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::ValueBound;
    ///
    /// assert_eq!(ValueBound::Depth.expected(), "a value that nests no deeper than 128");
    /// assert_eq!(
    ///     ValueBound::Size.expected(),
    ///     "a value of at most 1048576 bytes, written in its canonical form"
    /// );
    /// ```
    #[must_use]
    pub fn expected(self) -> String {
        match self {
            Self::Depth => format!("a value that nests no deeper than {VALUE_DEEPEST}"),
            Self::Size => {
                format!(
                    "a value of at most {VALUE_MOST_BYTES} bytes, written in its canonical form"
                )
            }
        }
    }
}
