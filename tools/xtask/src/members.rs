// SPDX-License-Identifier: Apache-2.0
//! What `members.toml` says: the members, and the checks that a change to each owes.

use std::path::{Path, PathBuf};

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use toml::Table;

use crate::reports::Report;

/// The file's name.
const FILE: &str = "members.toml";

/// The whole file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Members {
    /// Each member by its name, in the file's order.
    #[serde(deserialize_with = "ordered")]
    member: Vec<(String, Member)>,
    /// The budgets of the guides, which `cargo xtask guides` reads.
    #[serde(default, rename = "guides")]
    _guides: toml::Table,
}

/// One member.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "a field that no command reads yet is still held to the file's form"
)]
pub(crate) struct Member {
    /// What it is.
    holds: String,
    /// The folders of it that other members may read.
    #[serde(default)]
    publishes: Vec<String>,
    /// The members that it reads.
    #[serde(default)]
    reads: Vec<String>,
    /// The command that its checks need to have run, such as the one that installs its packages. It judges nothing.
    pub(crate) prepare: Option<String>,
    /// Each check by its name, in the order in which they run.
    #[serde(deserialize_with = "ordered")]
    pub(crate) check: Vec<(String, Check)>,
}

/// One check: a command, and how to read what it says.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Check {
    /// The command, run from the repository's root with no shell: its words are parted by spaces alone.
    pub(crate) run: String,
    /// What it does.
    #[serde(default)]
    pub(crate) kind: Kind,
    /// The folder that its tool names files from, where that is not the repository's root.
    pub(crate) at: Option<String>,
    /// The form of what it prints.
    pub(crate) report: Report,
    /// The seconds that it may run for, after which it is stopped, and is a finding. A check that names none runs for as long as it takes.
    pub(crate) limit: Option<u64>,
    /// What to do about a finding for which the tool names no fix. `{code}` stands for the tool's own name of the rule.
    pub(crate) fix: String,
}

/// What a check does.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    /// It reads the code.
    #[default]
    Lint,
    /// It runs tests, which `--fast` leaves out.
    Test,
}

/// Returns the repository's root, which is the nearest folder that holds the file.
pub(crate) fn root() -> Result<PathBuf, String> {
    let here = std::env::current_dir().map_err(|error| error.to_string())?;
    let mut above = here.ancestors();
    let root = above.find(|folder| folder.join(FILE).is_file());
    let root = root.ok_or_else(|| format!("no folder from `{}` up holds `{FILE}`", here.display()));
    root.map(Path::to_owned)
}

/// Returns the members that the file in `root` lists, or `one` of them alone.
pub(crate) fn chosen(root: &Path, one: Option<&str>) -> Result<Vec<(String, Member)>, String> {
    let text = std::fs::read_to_string(root.join(FILE)).map_err(|error| error.to_string())?;
    let Members { mut member, .. } =
        toml::from_str(&text).map_err(|error| format!("`{FILE}`: {error}"))?;
    if let Some(one) = one {
        let names = member
            .iter()
            .map(|(name, _)| format!("`{name}`"))
            .collect::<Vec<_>>();
        member.retain(|(name, _)| name == one);
        if member.is_empty() {
            return Err(format!(
                "`{one}` is no member: the members are {}",
                names.join(", ")
            ));
        }
    }
    Ok(member)
}

/// Reads a table as the list of its entries, in the file's order.
fn ordered<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    input: D,
) -> Result<Vec<(String, T)>, D::Error> {
    let entries = Table::deserialize(input)?.into_iter();
    entries
        .map(|(name, entry)| match entry.try_into() {
            Ok(read) => Ok((name, read)),
            Err(error) => Err(D::Error::custom(format!("`{name}`: {error}"))),
        })
        .collect()
}
