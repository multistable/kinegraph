// SPDX-License-Identifier: Apache-2.0
//! A leaf's arguments, as its description states them: its positional arguments, which its `template` writes as `<name>`, in their order, and its options, each a member of its `parameters` that is no positional one (command line §5, §7, §8).
//!
//! Written again from `src/line/options.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! An option is written `--` and the member's name, with a hyphen for each underscore, so `started_from` is `--started-from`. One whose schema is a boolean is a switch, one whose schema is an array is given once for each item, and any other takes one value. A positional argument written `<name>...` takes every positional word left: as a list, one value for each word, each judged by its form as it is read, where its schema is an array, and otherwise as one text, the words one space apart. In the template, an argument written just after an option that takes a value is that option's value, and no positional argument; one after a switch is.

use output::LeafDescription;
use serde_json::{Map, Value};

/// What an option takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Takes {
    /// Nothing: it is a switch, `true` where it is given.
    Nothing,
    /// One value.
    Value,
    /// A value each time that it is given.
    List,
}

/// An option of a leaf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeafOption {
    /// The member of `parameters` that it gives.
    pub(crate) member: String,
    /// What it takes.
    pub(crate) takes: Takes,
}

/// A positional argument of a leaf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Positional {
    /// The member of `parameters` that it gives.
    pub(crate) member: String,
    /// How many positional words it takes, and how it gives them.
    pub(crate) gives: Gives,
}

/// How a positional argument gives the words that it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gives {
    /// One word, as it is written.
    One,
    /// Every positional word left, as one text, the words one space apart.
    Joined,
    /// Every positional word left, as a list, one value for each word, each judged by its form as it is read.
    Listed,
}

/// Returns the members that `leaf`'s parameters state, each with its schema.
fn members(leaf: &LeafDescription) -> Option<&Map<String, Value>> {
    leaf.leaf().parameters.get("properties")?.as_object()
}

/// Returns `leaf`'s positional arguments, in the order of its template.
pub(crate) fn positionals(leaf: &LeafDescription) -> Vec<Positional> {
    let words = leaf.leaf().path.split(' ').count();
    let mut after_option = false;
    let mut found = Vec::new();
    for word in leaf.leaf().template.split_whitespace().skip(1 + words) {
        let word = word.trim_matches(['[', ']']);
        if let Some(option) = word.strip_prefix("--") {
            after_option = !option.contains('=') && takes(leaf, option) != Takes::Nothing;
            continue;
        }
        let named = word.strip_prefix('<');
        if let Some(named) = named.filter(|_| !after_option) {
            let (named, rest) = named
                .strip_suffix("...")
                .map_or((named, false), |named| (named, true));
            let member = named.trim_end_matches('>').to_owned();
            let listed = takes(leaf, &member) == Takes::List;
            let gives = match (rest, listed) {
                (false, _) => Gives::One,
                (true, false) => Gives::Joined,
                (true, true) => Gives::Listed,
            };
            found.push(Positional { member, gives });
        }
        after_option = false;
    }
    found
}

/// Returns what the option written `--` and `option` takes, by its member's schema: a value, where `leaf`'s parameters state no such member.
fn takes(leaf: &LeafDescription, option: &str) -> Takes {
    (members(leaf).and_then(|members| members.get(&member_of(option))))
        .map_or(Takes::Value, of_schema)
}

/// Returns the member of a leaf's arguments that the option `option` gives: its name after `--`, with an underscore for each hyphen, so `--started-from` gives `started_from`.
///
/// # Examples
///
/// ```
/// assert_eq!(kinegraph_cli_runtime::member_of("--started-from"), "started_from");
/// ```
#[must_use]
pub fn member_of(option: &str) -> String {
    option
        .strip_prefix("--")
        .unwrap_or(option)
        .replace('-', "_")
}

/// Returns what an option whose member's schema is `schema` takes.
fn of_schema(schema: &Value) -> Takes {
    match schema.get("type").and_then(Value::as_str) {
        Some("boolean") => Takes::Nothing,
        Some("array") => Takes::List,
        Some(_) | None => Takes::Value,
    }
}

/// Returns the word that gives `member` as an option.
pub(crate) fn word_of(member: &str) -> String {
    format!("--{}", member.replace('_', "-"))
}

/// Returns `leaf`'s options, each by its word, in the order of its parameters.
pub(crate) fn options(leaf: &LeafDescription) -> Vec<(String, LeafOption)> {
    let positional: Vec<String> = (positionals(leaf).into_iter())
        .map(|positional| positional.member)
        .collect();
    let Some(members) = members(leaf) else {
        return Vec::new();
    };
    (members.iter())
        .filter(|(member, _)| !positional.contains(member))
        .map(|(member, schema)| {
            let option = LeafOption {
                member: member.clone(),
                takes: of_schema(schema),
            };
            (word_of(member), option)
        })
        .collect()
}

/// Returns the member that excludes `member` among those that `args` holds, where `leaf`'s parameters say under `not`, whose `required` names the two, that one excludes the other (command line §7); none where no such member is given.
pub(crate) fn excluding<'l>(
    leaf: &'l LeafDescription,
    member: &str,
    args: &Map<String, Value>,
) -> Option<&'l str> {
    let named: Vec<&str> = (leaf.leaf().parameters.get("not"))
        .and_then(|not| not.get("required"))
        .and_then(Value::as_array)
        .map_or_default(|named| named.iter().filter_map(Value::as_str).collect());
    let others = || named.iter().copied().filter(|other| *other != member);
    let given = named.contains(&member) && others().all(|other| args.contains_key(other));
    given.then(|| others().next()).flatten()
}

/// Returns the members that `leaf`'s parameters require.
pub(crate) fn required(leaf: &LeafDescription) -> Vec<&str> {
    (leaf
        .leaf()
        .parameters
        .get("required")
        .and_then(Value::as_array))
    .map_or_default(|required| required.iter().filter_map(Value::as_str).collect())
}
