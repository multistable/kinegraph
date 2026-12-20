// SPDX-License-Identifier: Apache-2.0
//! A case: one question that the engine which kinegraph replaces was asked, and what it answered, as one line of a vector file.
//!
//! A line is one object of ASCII JSON, and holds these members and no other:
//!
//! - `id`: `<set>/<call>/<digest>`, the digest ten lowercase hexadecimal digits, which the export takes from the question; this program holds their form alone;
//! - `call`: what was asked, which names its slot in its set;
//! - `in`: the question's arguments, by name;
//! - `out`: the answer, `{"returned": …}` with `left` after it where the call changed an argument, or `{"refused": {"error": …}}` with a `note` after it, which no comparison reads, in that order, as the export writes them;
//! - `types`: what JSON cannot say of a value, by its pointer from the line's root;
//! - `moves`: the places that hold a fixed value in place of one that the run made, by pointer;
//! - `company`: `true`, on a case that may never leave the repository it was recorded in, and nowhere else. Such a case is read, and `folder.rs` refuses it;
//! - `test`: the test that asked it, by its name, its summary, its scenario and what it expected.

use crate::json::{self, Json};

/// The sets, each by its name, in the order of their numbers from 1.
pub(crate) const SETS: [&str; 10] = [
    "documents",
    "normalised",
    "expressions",
    "bindings",
    "decisions",
    "simulations",
    "runs",
    "commands",
    "records",
    "answers",
];

/// What JSON cannot say of a value, as a line's `types` names it.
const KINDS: [&str; 11] = [
    "integer",
    "nan",
    "inf",
    "-inf",
    "date-time",
    "date",
    "set",
    "duration",
    "bytes",
    "base64",
    "pairs",
];

/// Why a value moves from one run to the next, as a line's `moves` names it.
const MOVES: [&str; 3] = ["time", "id", "duration"];

/// How many hexadecimal digits of the question's digest an id holds.
const DIGEST: usize = 10;

/// One case, read from its line.
pub(crate) struct Case {
    /// Its id.
    pub(crate) id: String,
    /// The number of its set.
    pub(crate) set: usize,
    /// Whether it may never leave the repository it was recorded in.
    pub(crate) company: bool,
}

/// What makes a line no case: what is wrong with it, in words.
pub(crate) struct NotACase(pub(crate) String);

/// Returns the number of the set that a vector file holds, from its name, `<number>-<set>.jsonl`.
pub(crate) fn set_of_file(name: &str) -> Option<usize> {
    let (number, rest) = name.split_once('-')?;
    let set = number
        .parse::<usize>()
        .ok()
        .filter(|set| (1..=SETS.len()).contains(set))?;
    (number == set.to_string() && rest == format!("{}.jsonl", SETS.get(set - 1)?)).then_some(set)
}

/// Returns the case that one line holds.
pub(crate) fn read(line: &str) -> Result<Case, NotACase> {
    let value = json::read(line).map_err(|unread| NotACase(unread.to_string()))?;
    let Some(members) = value.members() else {
        return refuse("it is not an object".to_owned());
    };
    let known = [
        "id", "call", "in", "out", "types", "moves", "company", "test",
    ];
    if let Some((name, _)) = members
        .iter()
        .find(|(name, _)| !known.contains(&name.as_str()))
    {
        return refuse(format!(
            "it holds the member `{name}`, which a case has not"
        ));
    }
    let member = |name: &str| {
        value
            .get(name)
            .ok_or_else(|| NotACase(format!("it lacks the member `{name}`")))
    };
    let id = member("id")?
        .text()
        .ok_or_else(|| NotACase("its `id` is no text".to_owned()))?;
    let call = member("call")?.text().filter(|call| !call.is_empty());
    let call = call.ok_or_else(|| NotACase("its `call` is no text, or an empty one".to_owned()))?;
    let set = set_of_id(id, call)?;
    if member("in")?.members().is_none() {
        return refuse("its `in` is no object".to_owned());
    }
    out(member("out")?)?;
    places(member("types")?, "types", &KINDS)?;
    places(member("moves")?, "moves", &MOVES)?;
    test(member("test")?)?;
    if value
        .get("company")
        .is_some_and(|company| *company != Json::Bool(true))
    {
        return refuse(
            "its `company` is not `true`, which is the one value it may hold".to_owned(),
        );
    }
    Ok(Case {
        id: id.to_owned(),
        set,
        company: value.get("company").is_some(),
    })
}

/// Returns the number of the set that an id names, where the id has the form `<set>/<call>/<digest>`.
fn set_of_id(id: &str, call: &str) -> Result<usize, NotACase> {
    let wrong = || {
        NotACase(format!(
            "its id `{id}` is not `<set>/{call}/<digest>`, the digest {DIGEST} lowercase hexadecimal digits"
        ))
    };
    let (number, rest) = id.split_once('/').ok_or_else(wrong)?;
    let set = number
        .parse::<usize>()
        .ok()
        .filter(|set| (1..=SETS.len()).contains(set) && number == set.to_string());
    let digest = rest
        .strip_prefix(call)
        .and_then(|rest| rest.strip_prefix('/'));
    let hexadecimal = |digest: &&str| {
        digest.len() == DIGEST
            && digest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    };
    set.filter(|_| digest.is_some_and(|digest| hexadecimal(&digest)))
        .ok_or_else(wrong)
}

/// Holds an answer to its two forms: what was returned, or what refused.
fn out(answer: &Json) -> Result<(), NotACase> {
    let names: Vec<&str> = answer
        .members()
        .unwrap_or_default()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    let refused = answer.get("refused").and_then(|refused| refused.members());
    let error = refused.is_some_and(|members| members.len() == 1)
        && answer
            .get("refused")
            .and_then(|refused| refused.get("error"))
            .and_then(Json::text)
            .is_some();
    let held = match names.as_slice() {
        ["returned"] => true,
        ["returned", "left"] => answer.get("left").and_then(Json::members).is_some(),
        ["refused"] => error,
        ["refused", "note"] => error && answer.get("note").and_then(Json::text).is_some(),
        _ => false,
    };
    if held {
        Ok(())
    } else {
        refuse("its `out` is neither `{\"returned\": …}`, then an object `left` or none, nor `{\"refused\": {\"error\": <text>}}`, then a text `note` or none, in that order".to_owned())
    }
}

/// Holds a list of places to its form: an object whose each key is a pointer into `in` or `out`, and whose each value is one of `allowed`.
fn places(listed: &Json, name: &str, allowed: &[&str]) -> Result<(), NotACase> {
    let Some(members) = listed.members() else {
        return refuse(format!("its `{name}` is no object"));
    };
    for (at, what) in members {
        if !(at.starts_with("/in/") || at.starts_with("/out/")) {
            return refuse(format!(
                "its `{name}` lists `{at}`, which is no place in `in` or in `out`"
            ));
        }
        if !what.text().is_some_and(|what| allowed.contains(&what)) {
            return refuse(format!(
                "its `{name}` gives `{at}` a value that is none of {}",
                allowed.join(", ")
            ));
        }
    }
    Ok(())
}

/// Holds the test that asked to its four texts.
fn test(asked_by: &Json) -> Result<(), NotACase> {
    let names = ["name", "summary", "scenario", "expected"];
    let members = asked_by.members().unwrap_or_default();
    let held = members.len() == names.len()
        && names
            .iter()
            .all(|name| asked_by.get(name).and_then(Json::text).is_some());
    if held {
        Ok(())
    } else {
        refuse("its `test` is not an object of the four texts `name`, `summary`, `scenario` and `expected`".to_owned())
    }
}

/// Returns the refusal that `what` says.
fn refuse<T>(what: String) -> Result<T, NotACase> {
    Err(NotACase(what))
}
