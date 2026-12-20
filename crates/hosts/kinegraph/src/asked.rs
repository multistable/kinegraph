// SPDX-License-Identifier: Apache-2.0
//! What the words after the program's name ask of it. A value of an option is passed on as it is written: the server's settings judge it.

use std::ffi::OsString;
use std::fmt;

/// The options that `serve` takes, each with a value: the file of the server's settings, and two of its settings.
const OPTIONS: [&str; 3] = ["--config", "--mode", "--listen"];

/// What the words ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// The program's description, printed.
    Describe,
    /// A server, given these options, each by its name with its value, in their order.
    Serve(Vec<(&'static str, String)>),
}

/// That the words ask for nothing that the program does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Refused;

impl Asked {
    /// Returns what `words` ask for.
    ///
    /// # Errors
    ///
    /// [`Refused`] where they ask for nothing that the program does: they are no command, or give `serve` an option that it does not take, one with no value, or one twice.
    pub(crate) fn read(words: &[OsString]) -> Result<Self, Refused> {
        let words: Option<Vec<&str>> = words.iter().map(|word| word.to_str()).collect();
        match words.as_deref() {
            Some(["describe"]) => Ok(Self::Describe),
            Some(["serve", options @ ..]) => given(options).map(Self::Serve).ok_or(Refused),
            Some(_) | None => Err(Refused),
        }
    }
}

/// Returns each option that `words` give, by its name with its value: the next word, or what follows `=` in the same word. None where a word is no option of `serve`, has no value, or names one given before.
fn given(words: &[&str]) -> Option<Vec<(&'static str, String)>> {
    let mut words = words.iter();
    let mut given: Vec<(&'static str, String)> = Vec::new();
    while let Some(word) = words.next() {
        let (name, value) = match word.split_once('=') {
            Some(named) => named,
            None => (*word, *words.next()?),
        };
        let name = OPTIONS.into_iter().find(|option| *option == name)?;
        if given.iter().any(|(before, _)| *before == name) {
            return None;
        }
        given.push((name, value.to_owned()));
    }
    Some(given)
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "usage: kinegraph describe\n       kinegraph serve [--config <file>] [--mode <mode>] [--listen <address>:<port>]",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Refused};

    /// Returns what the words of `line` ask for.
    fn read(line: &str) -> Result<Asked, Refused> {
        let words: Vec<_> = line.split_whitespace().map(Into::into).collect();
        Asked::read(&words)
    }

    /// `serve` takes its three options in any order, each with its value as the next word or after `=`, and passes them on as they were given.
    ///
    /// Scenario: `serve` with no option; with `--listen` and its value; and with the three, one of them written with `=`.
    ///
    /// Expected behavior:
    /// - a server, given no option, then `--listen`, then the three in their order, each with its value as it was written.
    #[test]
    fn a_server_is_given_its_options_as_they_are_written() {
        let given = |options: &[(&'static str, &str)]| {
            let options = options
                .iter()
                .map(|(name, value)| (*name, (*value).to_owned()));
            Ok(Asked::Serve(options.collect()))
        };

        assert_eq!(read("serve"), given(&[]));
        assert_eq!(
            read("serve --listen [::1]:5463"),
            given(&[("--listen", "[::1]:5463")])
        );
        assert_eq!(
            read("serve --mode=production --config ./settings.toml --listen 0.0.0.0:80"),
            given(&[
                ("--mode", "production"),
                ("--config", "./settings.toml"),
                ("--listen", "0.0.0.0:80"),
            ])
        );
    }
}
