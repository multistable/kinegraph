// SPDX-License-Identifier: Apache-2.0
//! The one form of a finding, and the one form of a tool that failed.
//!
//! Both are from <https://github.com/multistable/munus> at 5ab447bd31afb14566779abdb615758c324d802e, by The munus Authors, and so are the three forms that a finding is printed in.

use serde::Serialize;

/// One thing wrong with the tree: where it is, what it is, and what to do.
#[derive(Debug, Serialize)]
pub(crate) struct Finding {
    /// The file, from the repository's root, with `/` between its parts; a member's folder where the tool names no file.
    pub(crate) path: String,
    /// The line, counted from 1.
    pub(crate) line: u32,
    /// The rule that is broken, such as `ruff/T201`, or `test` for a test that fails.
    pub(crate) rule: String,
    /// What is wrong, as full sentences.
    pub(crate) message: String,
    /// What to do, as full sentences.
    pub(crate) fix: String,
}

/// The form that findings are printed in, each as one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// `[rule] path:line: what — fix: how`, for people and agents.
    Text,
    /// A JSON object, for tools.
    Json,
    /// A workflow command, which GitHub shows beside the line of code. Its log shows the words alone, so they say the place too.
    Github,
}

impl Finding {
    /// Returns the fault that it names, which two checks may both meet. Findings sort by it, and so by their place.
    pub(crate) fn fault(&self) -> (&str, u32, &str, &str) {
        (&self.path, self.line, &self.rule, &self.message)
    }

    /// Returns the finding in `form`.
    pub(crate) fn print(&self, form: Form) -> serde_json::Result<String> {
        let Self {
            path,
            line,
            rule,
            message,
            fix,
        } = self;
        let says = format!("[{rule}] {path}:{line}: {message} — fix: {fix}");
        Ok(match form {
            Form::Text => says,
            Form::Json => serde_json::to_string(self)?,
            Form::Github => {
                let property = |text: &str| escaped(text).replace(':', "%3A").replace(',', "%2C");
                let (path, rule) = (property(path), property(rule));
                format!(
                    "::error file={path},line={line},title={rule}::{}",
                    escaped(&says)
                )
            }
        })
    }
}

/// A tool that could not do its work, in words. It is never the fault of the code that the tool judges, so it is no finding.
#[derive(Debug)]
pub(crate) struct Failure(String);

impl Failure {
    /// Returns the failure of `tool`: what happened, and what to do.
    pub(crate) fn new(tool: &str, message: &str, fix: &str) -> Self {
        let (message, fix) = (sentence(message), sentence(fix));
        Self(format!("tool `{tool}` failed: {message} — fix: {fix}"))
    }

    /// Returns the failure as one line: for GitHub the command that shows it, and otherwise the words.
    pub(crate) fn print(&self, form: Form) -> String {
        match form {
            Form::Text | Form::Json => self.0.clone(),
            Form::Github => format!("::error title=a tool failed::{}", escaped(&self.0)),
        }
    }
}

/// Returns `text` as full sentences on one line: a capital first, and a full stop last.
pub(crate) fn sentence(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut letters = flat.trim_end_matches([':', ',', ';', '.']).chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let end = if flat.ends_with(['!', '?']) { "" } else { "." };
    first.chain(letters).chain(end.chars()).collect()
}

/// Escapes the text of a workflow command.
fn escaped(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}
