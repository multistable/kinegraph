// SPDX-License-Identifier: Apache-2.0
//! What the words after the program's name ask of it. A value of an option is passed on as it is written: the server's settings judge it.

use std::ffi::OsString;
use std::fmt;

/// The option that names the file of the server's settings. The others that `serve` takes are those of its settings that a start takes as options ([`settings::options`]).
pub(crate) const CONFIG: &str = "--config";

/// Returns each option that `serve` takes, each with a value: [`CONFIG`], then the settings' own.
fn options() -> impl Iterator<Item = &'static str> {
    std::iter::once(CONFIG).chain(settings::options())
}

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
        let name = options().find(|option| *option == name)?;
        if given.iter().any(|(before, _)| *before == name) {
            return None;
        }
        given.push((name, value.to_owned()));
    }
    Some(given)
}

impl fmt::Display for Refused {
    /// Writes the commands to give, with each option that `serve` takes.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "usage: kinegraph describe\n       kinegraph serve"
        )?;
        for option in options() {
            let value = if option == CONFIG {
                "file"
            } else {
                option.trim_start_matches('-')
            };
            write!(formatter, " [{option} <{value}>]")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Refused};
    use crate::asked::options;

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

    /// `serve` takes `--config` and each option of the settings' table, and refuses one that the table lacks; the usage line names each.
    ///
    /// Scenario: `serve` is given each option that it takes, with a value; then `--store`, which the table names no option of; and the usage line is written.
    ///
    /// Expected behavior:
    /// - each option is taken, with its value;
    /// - `--store` is refused;
    /// - the usage line is the two commands, `serve` with `--config <file>`, `--mode <mode>` and `--listen <listen>`.
    #[test]
    fn serve_takes_the_options_of_the_settings_table() {
        for option in options() {
            assert_eq!(
                read(&format!("serve {option} x")),
                Ok(Asked::Serve(vec![(option, "x".to_owned())])),
                "{option}"
            );
        }
        assert_eq!(read("serve --store memory"), Err(Refused));
        assert_eq!(
            Refused.to_string(),
            "usage: kinegraph describe\n       kinegraph serve [--config <file>] [--mode <mode>] [--listen <listen>]"
        );
    }
}
