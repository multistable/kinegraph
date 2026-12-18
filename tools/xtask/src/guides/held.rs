// SPDX-License-Identifier: Apache-2.0
//! "Held by": each name in backticks that a guide gives after the words, in the same sentence of its paragraph, is something that holds. The words before a name say what it is: after `check` a check of `members.toml`, after `setting` a key of a TOML, JSON or YAML file, and after `in` or `of` a path, such a key or a definition. Other names are read by their form: `ast-grep/<rule>` a rule of ours, a tool's rule by its prefix, a path, and else a definition, `fn`, `def` or `function`, of that name. The form is that of <https://github.com/multistable/ordy>'s `claims/held.rs`.

use std::collections::BTreeSet;
use std::path::Path;

/// The prefixes of a tool's own rules, which are read by their prefix alone.
const TOOLS: [&str; 7] = [
    "ruff/", "clippy/", "rustc/", "rustdoc/", "oxlint/", "pyright/", "tsc/",
];

/// What a name may be held by.
pub(super) struct Holders {
    /// The checks of `members.toml`.
    pub(super) checks: BTreeSet<String>,
    /// The tracked TOML, JSON and YAML files, whole.
    pub(super) settings: String,
    /// The tracked files of code, whole.
    pub(super) code: String,
}

/// What the words before a name say it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    /// A check.
    Check,
    /// A setting's key.
    Setting,
    /// A place where a holder stands, after `in` or `of`: a path, a table of a setting's file, or a definition.
    Place,
    /// Nothing: the name is read by its form.
    Form,
}

impl Holders {
    /// Returns the holders among `files`, with the checks `checks`.
    pub(super) fn new(files: &[&str], checks: BTreeSet<String>) -> Self {
        let read = |ends: &[&str]| -> String {
            let kept = files
                .iter()
                .filter(|file| ends.iter().any(|end| file.ends_with(end)));
            kept.filter_map(|file| std::fs::read_to_string(file).ok())
                .collect::<Vec<_>>()
                .join("\n")
        };
        Self {
            checks,
            settings: read(&[".toml", ".json", ".jsonc", ".yaml"]),
            code: read(&[".rs", ".py", ".ts", ".tsx"]),
        }
    }

    /// Returns whether `name`, said as `said`, holds.
    fn holds(&self, said: Said, name: &str) -> bool {
        // A rule or a path is read by its form wherever it stands.
        let formed = name.contains('/');
        match (said, name.strip_prefix("ast-grep/")) {
            (Said::Check, _) if !formed => self.checks.contains(name),
            (Said::Setting, _) if !formed => keyed(&self.settings, name),
            (Said::Place, _) if !formed => {
                Path::new(name).exists() || keyed(&self.settings, name) || self.defines(name)
            }
            (_, Some(rule)) => std::fs::read_dir("tools/xtask/rules")
                .into_iter()
                .flatten()
                .flatten()
                .any(|file| {
                    file.file_name()
                        .to_string_lossy()
                        .starts_with(&format!("{rule}."))
                }),
            (_, None) if TOOLS.iter().any(|tool| name.starts_with(tool)) => true,
            (_, None) if formed => Path::new(name).exists(),
            (_, None) => self.defines(name),
        }
    }

    /// Returns whether the code defines `name`.
    fn defines(&self, name: &str) -> bool {
        ["fn", "def", "function"]
            .iter()
            .any(|word| bounded(&self.code, &format!("{word} {name}")))
    }
}

/// Returns whether `text` holds `name` as a key: a table written whole, or a name on boundaries that a `=` or `:` follows, after a closing quote and blanks.
fn keyed(text: &str, name: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-'));
    let table = name.starts_with('[') && text.contains(name);
    table
        || text.match_indices(name).any(|(at, _)| {
            let before = text.get(..at).and_then(|before| before.chars().next_back());
            let after = text.get(at + name.len()..).unwrap_or_default();
            let then = after.trim_start_matches(['"', '\'', ' ']);
            !word(before)
                && !word(after.chars().next())
                && (then.starts_with('=') || then.starts_with(':'))
        })
}

/// Returns whether `text` holds `name` with no letter, digit or `_` on either side.
fn bounded(text: &str, name: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(name).any(|(at, _)| {
        let before = text.get(..at).and_then(|before| before.chars().next_back());
        let after = text
            .get(at + name.len()..)
            .and_then(|after| after.chars().next());
        !word(before) && !word(after)
    })
}

/// Returns a fault for each name after "held by" in the guide `file`, which holds `text`, that holds nothing.
pub(super) fn faults(file: &str, text: &str, holders: &Holders) -> Vec<String> {
    let mut faults = Vec::new();
    for (starts, joined) in paragraphs(text) {
        let line = |offset: usize| {
            starts
                .iter()
                .rev()
                .find(|(start, _)| *start <= offset)
                .map_or(1, |(_, line)| *line)
        };
        for (at, _) in joined.to_lowercase().match_indices("held by") {
            let sentence = joined.get(at..).unwrap_or_default();
            let sentence = sentence.split(". ").next().unwrap_or(sentence);
            let (mut said, mut offset) = (Said::Form, at);
            for (number, part) in sentence.split('`').enumerate() {
                if number % 2 == 0 {
                    said = saying(part, said);
                } else if !holders.holds(said, part) {
                    faults.push(format!("{file}:{}: `{part}` is held by nothing: no check, setting, rule, path or definition is named so", line(offset)));
                }
                offset += part.len() + 1;
            }
        }
    }
    faults
}

/// Returns what the words `words` before a name say it is, where the words before the last name said `last`. A list goes on saying what its first name said, but a place ends it.
fn saying(words: &str, last: Said) -> Said {
    let words = words.trim();
    if words.ends_with("check") || words.ends_with("checks") {
        Said::Check
    } else if words.ends_with("setting") || words.ends_with("settings") {
        Said::Setting
    } else if [" in", " of"]
        .iter()
        .any(|word| format!(" {words}").ends_with(word))
    {
        Said::Place
    } else if matches!(words, "," | "and" | ", and" | "or" | ", or") && last != Said::Place {
        last
    } else {
        Said::Form
    }
}

/// Returns each paragraph of `text` outside fenced blocks, as one line, with the offset at which each of its lines starts and that line's number.
fn paragraphs(text: &str) -> Vec<(Vec<(usize, usize)>, String)> {
    let mut all = vec![(Vec::new(), String::new())];
    let mut fenced = false;
    for (number, line) in text.lines().enumerate() {
        let fence = super::fence(line);
        fenced ^= fence;
        if fenced || fence || line.trim().is_empty() {
            all.push((Vec::new(), String::new()));
        } else if let Some((starts, joined)) = all.last_mut() {
            starts.push((joined.len(), number + 1));
            joined.push_str(line);
            joined.push(' ');
        }
    }
    all.retain(|(starts, _)| !starts.is_empty());
    all
}
