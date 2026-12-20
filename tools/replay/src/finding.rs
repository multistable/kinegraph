// SPDX-License-Identifier: Apache-2.0
//! A finding of the referee, and the one form in which it is printed: GitHub's workflow command of an error, titled by the rule's word, with the mend on its last line after `help: `. `cargo xtask verify` reads that form, as it reads the program's of any member whose check `members.toml` gives the report `github`.

use std::fmt;

/// One fault in the folder: where it is, what is wrong, and what to do.
pub(crate) struct Finding {
    /// The rule's word.
    pub(crate) rule: &'static str,
    /// The file, from where the program was run.
    pub(crate) file: String,
    /// The line, from 1.
    pub(crate) line: usize,
    /// What is wrong.
    pub(crate) what: String,
    /// What to do.
    pub(crate) fix: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said = format!("{}\nhelp: {}", self.what, self.fix);
        write!(
            f,
            "::error title={},file={},line={}::{}",
            property(self.rule),
            property(&self.file),
            self.line,
            data(&said)
        )
    }
}

/// Returns a message as GitHub's form escapes it. The percent sign comes first, so that what it gives is not escaped again.
fn data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Returns a property's value as GitHub's form escapes it.
fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}
