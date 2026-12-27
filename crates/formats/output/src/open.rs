// SPDX-License-Identifier: Apache-2.0
//! A published schema of what a server or the program writes, as the contract of a reader in another language: it takes every reply, line and event of its file that a build of its version may write, as versions §2 says of a word of a set and the page of each sum says of its cases.
//!
//! Two words of the versions page are said here (versions §2, §7). A *later word* is a word that a later build of the version adds to a set that its page does not call closed, and a reader takes it as a name and reads on (versions §2). A *later case* is a case that such a build adds to a sum, which the pages call a union, and a reader takes what every case holds and reads on: of a sum under a tag, one whose tag is a later word (versions §2); of another, one that the sum's page leaves to a later build, as scenario §6 does a difference of an entry of `receipts`, and command line §8 a check whose row a later change adds.
//!
//! A later word never raises the version (API §9, command line §3 item 3). So every set of words that a reader reads is opened, by default, wherever it stands, and only the definitions of [`CLOSED`] stay as they are. A set keeps this build's words where it is stated, so that a writer in any language writes with them alone, and a reader takes a later one beside them:
//!
//! - where a reader reads a set of words, a definition or one stated in place, it takes this build's words or a later one: a text, or a whole number from the least that the set states, 0 where it states none, and at most 9,007,199,254,740,991, where the set's words are numbers, as an edition's is from 1;
//! - a sum under a tag keeps its cases and takes a later one, which holds what [`common`] says every case holds, whose tag is a text that none of its cases holds, and which still requires its tag, so that a case of this build that is not in form is still refused; of a sum of [`LATER_HOLDS`], it requires only what its page says that a later case holds, and of a sum of [`LATER_STATES`], it states besides the member that its page gives a reader of a later case.
//!
//! A set is what a type states as a set, a `oneOf`, an `anyOf` or an `enum` of words, even of one word, as an edition's is; a constant is what a type states as one `const`, as a line's `format_version`, a sum's tag in each case and the development identity's name are, and is no set. So whether a word may grow is decided where its type is written, and the transform guesses nothing.
//!
//! Every published sum has something that tells its cases apart, and its schema says what. A sum under a tag is told apart by its tag, and is given its later case here. A sum told apart otherwise states what tells its cases apart where its type is written, with the later case of a value of it that this build does not state, and its doc says so. A sum whose cases leave no value for a later case takes none: one told apart by a boolean, as the line is by `ok`, and one whose cases take every value of what tells them apart, as what `whoami` answers is told apart by the principal. A file's root that is any of its parts is no sum of its own: each part is judged by its own definition. No other sum stands exact unless its page calls it closed, and nothing else is opened. A set or a sum is found by its shape, not by its name, so a set that a formats crate adds is open in each reply that reaches it. The transform is given the files of [`replies`](crate::generated::replies) alone, the schema of the worker's calls among them, whose replies a worker reads. What a client sends beside a reply in one of these files is left as it is, with what it alone reaches, since the build that receives it refuses a word that it does not take (versions §2). The members that no object of a reply refuses are taken out before, for the files that `replies` passes through it, by `read_past`. What this build writes is held by its Rust types, which are closed sums, and by the tests of the writer.

use std::collections::BTreeSet;

use schemars::Schema;
use serde_json::{Map, Value, json};

use crate::generated::most::state_most;

/// The definitions of the published schemas that a page calls closed, each with the page's sentence. The others that the pages call closed are no definition of a schema: `format_version` is one constant (command line §3 item 3), and an exit class, which a leaf's error writes as its `exit` in `leaf.v1.json`, is a whole number between bounds, no set, and stays closed as one.
pub(crate) const CLOSED: [(&str, &str); 4] = [
    (
        "Code",
        "The seven codes, the eight exit classes and the two values of `answers` are closed (command line §3 item 4).",
    ),
    (
        "Answers",
        "who can clear the refusal, `caller` or `server`; the set is closed (command line §2).",
    ),
    (
        "Class",
        "These classes, and the two values of a reason's `answers` (below), are closed (API §4).",
    ),
    (
        "Effect",
        "what the leaf does to what it works on: `read`, `write` or `destructive`. The set is closed (command line §7).",
    ),
];

/// The sums under a tag whose page gives a case that holds less than every case of this build does, each with the members that a case of a later build holds and the page's sentence: a later case of each requires those alone, and states the form of every member that every case of this build holds, where it is there. Of a change, `retired` holds those members alone (deployments §6), so what every case of this build holds is the row's members, and the row keeps a later case to them whatever cases a build makes.
pub(crate) const LATER_HOLDS: [(&str, &[&str], &str); 1] = [(
    "Change",
    &["change", "workflow"],
    "A reader that does not know the word by which a change says which of the three it is (§6), its `change` (API §7.2), takes what is live from the change alone: the revision that it names, and none where it names none (deployments §7).",
)];

/// The sums under a tag whose page gives a reader of a later case a member that not every case of this build holds, each with the member, the later case's description, and the member's, which says the page's sentence: a later case of each states the member, in the form that the cases that hold it state, and does not require it. Where [`LATER_HOLDS`] says what a later case must hold, where that is less than every case holds, this says what it may state beside it.
pub(crate) const LATER_STATES: [(&str, &str, &str, &str); 2] = [
    (
        "Run",
        "ended_at",
        "Of a case that a later build adds: the members that every case holds, and `ended_at` where the run has ended.",
        "The instant at which the run ended, where it has ended. A reader that does not know the status reads this member: the run has ended where it is there, and is live otherwise (record §2, §3).",
    ),
    (
        "Change",
        "revision",
        "Of a case that a later build adds: the members that every case holds, and `revision` where it names one.",
        "The revision that the change names, where it names one. A reader that does not know the word by which a change says which of the three it is (§6), its `change` (API §7.2), takes what is live from the change alone: the revision that it names, and none where it names none (deployments §7).",
    ),
];

/// The description of the case that a sum takes of a later build.
const LATER_CASE: &str = "Of a case that a later build adds: the members that every case holds.";

/// Returns the schema `text` as the contract of a reader of its version: every set of words that a reader reads, but those of [`CLOSED`], is opened, and so is every sum under a tag. `sent` names the definitions of what a client sends beside the reply, which stay as they are, with what they alone reach.
pub(crate) fn opened(text: &str, sent: &[&str]) -> String {
    let Ok(Value::Object(mut schema)) = serde_json::from_str::<Value>(text) else {
        return text.to_owned();
    };
    let mut definitions = match schema.remove("$defs") {
        Some(Value::Object(definitions)) => definitions,
        Some(_) | None => Map::new(),
    };
    let mut root = Value::Object(schema);
    let read = reader_reads(&root, &definitions, sent);
    let sets = sets(&definitions);
    open(&mut root, &sets, None);
    for (name, definition) in &mut definitions {
        if read.contains(name) && words(definition).is_empty() {
            open(definition, &sets, Some(name));
        }
    }
    if let Value::Object(root) = &mut root
        && !definitions.is_empty()
    {
        root.insert("$defs".to_owned(), Value::Object(definitions));
    }
    format!("{root:#}\n")
}

/// Returns the names of the definitions that a reader reads: those that the root reaches, and those that stand alone, which no schema of the file refers to, each with what it reaches; but none of `sent`, and nothing that only they reach.
fn reader_reads(root: &Value, definitions: &Map<String, Value>, sent: &[&str]) -> BTreeSet<String> {
    let mut referred = BTreeSet::new();
    let mut next: Vec<&Value> = vec![root];
    next.extend(definitions.values());
    while let Some(value) = next.pop() {
        if let Some(name) = referred_name(value) {
            referred.insert(name.to_owned());
        }
        next.extend(children(value));
    }
    let alone = (definitions.iter())
        .filter(|(name, _)| !referred.contains(name.as_str()) && !sent.contains(&name.as_str()));
    let mut found: BTreeSet<String> = alone.map(|(name, _)| name.clone()).collect();
    let mut next: Vec<&Value> = vec![root];
    next.extend(found.iter().filter_map(|name| definitions.get(name)));
    while let Some(value) = next.pop() {
        if let Some(name) = referred_name(value)
            && !sent.contains(&name)
            && found.insert(name.to_owned())
            && let Some(definition) = definitions.get(name)
        {
            next.push(definition);
        }
        next.extend(children(value));
    }
    found
}

/// Returns the name of the definition that `value` refers to, where it is a reference to one of its file's definitions.
fn referred_name(value: &Value) -> Option<&str> {
    (value.get("$ref").and_then(Value::as_str)).and_then(|to| to.strip_prefix("#/$defs/"))
}

/// Returns the values that `value` holds: an object's members or a list's items.
fn children(value: &Value) -> Vec<&Value> {
    match value {
        Value::Object(object) => object.values().collect(),
        Value::Array(items) => items.iter().collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    }
}

/// Returns each definition that is a set of words, but those of [`CLOSED`], by its name, with the later word that a reader takes beside it.
fn sets(definitions: &Map<String, Value>) -> Map<String, Value> {
    let open = (definitions.iter())
        .filter(|(name, _)| !CLOSED.iter().any(|(closed, _)| closed == name))
        .filter_map(|(name, definition)| {
            let words = words(definition);
            (!words.is_empty()).then(|| (name.clone(), later_word(definition, &words)))
        });
    open.collect()
}

/// Opens every set of words in `schema`, from the innermost out: a reference to a set of `sets`, a set of words stated in place and a sum under a tag, each found by its shape. `named` is the name of the definition that `schema` is, where it is one, which a later case of the sum that it is takes in its title. What a `not` or an `if` states is left as it is: a word or a case there is one that the schema refuses or asks after, not one that a reader reads, and to open it would refuse more.
fn open(schema: &mut Value, sets: &Map<String, Value>, named: Option<&str>) {
    match schema {
        Value::Object(object) => {
            let read = (object.iter_mut())
                .filter(|(keyword, _)| !matches!(keyword.as_str(), "not" | "if"));
            read.for_each(|(_, member)| open(member, sets, None));
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                open(item, sets, None);
            }
            return;
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return,
    }
    let later = referred_name(schema)
        .and_then(|name| sets.get(name))
        .cloned();
    let stated = words(schema);
    if let Some(later) = later {
        *schema = or_later(schema, &later);
    } else if !stated.is_empty() {
        *schema = or_later(schema, &later_word(schema, &stated));
    } else if let Some(tag) = tag(schema) {
        add_later_case(schema, &tag, named);
    }
}

/// Returns `set`, a set of words or a reference to one, as this build's words or `later`, with the set's description, where it has one, said of both.
fn or_later(set: &Value, later: &Value) -> Value {
    let mut set = set.clone();
    let said = set
        .as_object_mut()
        .and_then(|set| set.remove("description"));
    let mut open = Map::new();
    open.insert("anyOf".to_owned(), json!([set, later]));
    if let Some(said) = said {
        open.insert("description".to_owned(), said);
    }
    Value::Object(open)
}

/// Returns the later word of `set`, a set whose words are `words`: a text, or a whole number at most 9,007,199,254,740,991 where its words are numbers, since that is the form of its words and a later build may add any whole number that a published number may be, whose most [`state_most`] states as it does of a number of 64 bits (types §2.6).
///
/// A later number's least is the `minimum` that the set states, and 0 where it states none, since the set's least is what its page counts its words from, as versions §2 counts editions from 1, and a number of no sign is never below 0.
fn later_word(set: &Value, words: &[(Value, Option<String>)]) -> Value {
    if words.iter().all(|(word, _)| word.is_u64()) {
        let least = (set.get("minimum").and_then(Value::as_u64)).unwrap_or(0);
        let mut later = Map::from_iter([
            ("type".to_owned(), json!("integer")),
            ("minimum".to_owned(), json!(least)),
            ("format".to_owned(), json!("uint64")),
            (
                "description".to_owned(),
                json!(
                    "A number that a later build adds to the set, which a reader takes as a name, and reads on (versions §2)."
                ),
            ),
        ]);
        state_most(&mut later);
        Value::Object(later)
    } else {
        json!({
            "type": "string",
            "description": "A word that a later build adds to the set, which a reader takes as a name, and reads on (versions §2).",
        })
    }
}

/// Adds to a sum under `tag` the case of one that a later build adds, an object that holds what [`common`] says every case holds, whose tag is a text that none of the cases holds, and which requires the tag; a sum of [`LATER_HOLDS`] requires only the members that its row names, and one of [`LATER_STATES`] states its row's member, which it does not require, and takes its row's description. The cases become an `anyOf`, as a later case is told from the others by its tag alone. A sum that is a definition `named` gives its later case the title of the name and `Later`, by which a model in another language names the case, as it names the others by theirs; a sum stated in place gives none.
fn add_later_case(schema: &mut Value, tag: &str, named: Option<&str>) {
    let Value::Object(object) = schema else {
        return;
    };
    let Some(Value::Array(cases)) = object.remove("oneOf").or_else(|| object.remove("anyOf"))
    else {
        return;
    };
    let (mut properties, mut needed) = common(&cases);
    if let Some((_, held, _)) = LATER_HOLDS.iter().find(|(sum, _, _)| Some(*sum) == named) {
        needed = held.iter().map(|member| json!(member)).collect();
    }
    let known: Vec<Value> = (cases.iter())
        .filter_map(|case| case.pointer(&format!("/properties/{tag}/const")).cloned())
        .collect();
    properties.insert(
        tag.to_owned(),
        json!({
            "type": "string",
            "not": {"enum": known},
            "description": "The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2).",
        }),
    );
    let tag = json!(tag);
    if !needed.contains(&tag) {
        needed.push(tag);
    }
    let mut described = LATER_CASE;
    if let Some((_, member, case, said)) = LATER_STATES.iter().find(|(sum, ..)| Some(*sum) == named)
        && let Some(Value::Object(stated)) = (cases.iter())
            .find_map(|case| case.pointer(&format!("/properties/{member}")))
            .cloned()
    {
        let mut stated = stated;
        stated.insert("description".to_owned(), json!(said));
        properties.insert((*member).to_owned(), Value::Object(stated));
        described = case;
    }
    let mut later = Map::new();
    later.insert("type".to_owned(), json!("object"));
    later.insert("properties".to_owned(), Value::Object(properties));
    later.insert("required".to_owned(), Value::Array(needed));
    if let Some(named) = named {
        later.insert("title".to_owned(), json!(format!("{named}Later")));
    }
    later.insert("description".to_owned(), json!(described));
    let mut all = cases;
    all.push(Value::Object(later));
    object.insert("anyOf".to_owned(), Value::Array(all));
}

/// Adds to a sum told apart by its one member, whose every case is an object of one member named for the case, as its `oneOf` states them, the later case: an object of one member, named for none of the cases. The later case refuses each case's own member, since the sum's cases are told apart by it, and they stay a `oneOf`; a file that is read past leaves the sum's definition, as `read_past` does a sum whose cases are told apart by what each refuses. The later case takes the title of the name `named` and `Later`, as [`add_later_case`] titles one, and `description`, which says what the sum's page leaves to a later build.
pub(crate) fn add_later_member_case(schema: &mut Schema, named: &str, description: &str) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    let members: Map<String, Value> = (cases.iter())
        .filter_map(|case| case.pointer("/required/0").and_then(Value::as_str))
        .map(|member| (member.to_owned(), Value::Bool(false)))
        .collect();
    cases.push(json!({
        "type": "object",
        "title": format!("{named}Later"),
        "description": description,
        "properties": members,
        "minProperties": 1,
        "maxProperties": 1,
    }));
}

/// Returns the cases of `schema`: its `oneOf`, or its `anyOf`, where it has one.
fn cases(schema: &Value) -> Option<&Vec<Value>> {
    (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array)
}

/// Returns the words that a schema of a set of words states, each with its description: a `oneOf` or an `anyOf` of constants, or an `enum`, all texts or all whole numbers. A schema that is no set of words gives none, and so does a set that mixes texts and numbers, which then stays closed, since neither form takes all its words.
fn words(schema: &Value) -> Vec<(Value, Option<String>)> {
    let found = stated_words(schema);
    let texts = found.iter().all(|(word, _)| word.is_string());
    let numbers = found.iter().all(|(word, _)| word.is_u64());
    if texts || numbers { found } else { Vec::new() }
}

/// Returns the constants that a `oneOf`, an `anyOf` or an `enum` of `schema` states, each a text or a whole number, with each one's description; none where a case is no such constant.
fn stated_words(schema: &Value) -> Vec<(Value, Option<String>)> {
    let word = |value: &Value| value.is_string() || value.is_u64();
    if let Some(cases) = cases(schema) {
        let consts: Option<Vec<(Value, Option<String>)>> = cases
            .iter()
            .map(|case| {
                let stated = case.get("const").filter(|value| word(value))?;
                let said = case.get("description").and_then(Value::as_str);
                Some((stated.clone(), said.map(str::to_owned)))
            })
            .collect();
        return consts.unwrap_or_default();
    }
    let listed = schema.get("enum").and_then(Value::as_array);
    listed
        .filter(|words| words.iter().all(word))
        .map_or_default(|words| words.iter().map(|one| (one.clone(), None)).collect())
}

/// Returns the members that every case of `schema` states as one constant, each with the constants that the cases give it.
fn constants(schema: &Value) -> Vec<(String, Vec<Value>)> {
    let Some(cases) = cases(schema) else {
        return Vec::new();
    };
    let members = |case: &Value| case.get("properties").and_then(Value::as_object).cloned();
    let first = cases.first().and_then(members).unwrap_or_default();
    first
        .keys()
        .filter_map(|name| {
            let each: Option<Vec<Value>> = cases
                .iter()
                .map(|case| case.pointer(&format!("/properties/{name}/const")).cloned())
                .collect();
            each.map(|each| (name.clone(), each))
        })
        .collect()
}

/// Returns the tag of a sum under a tag: the one member that every case states as one text, a word of its own in each case. A sum whose cases state a member as a constant of another form, as a line's `ok` is `true` or `false`, has no tag, and stays as it is.
fn tag(schema: &Value) -> Option<String> {
    let texts: Vec<String> = constants(schema)
        .into_iter()
        .filter(|(_, each)| each.iter().all(Value::is_string))
        .map(|(name, _)| name)
        .collect();
    match texts.as_slice() {
        [tag] => Some(tag.clone()),
        [] | [_, _, ..] => None,
    }
}

/// Returns what every one of `cases` holds, which a case that a later build adds holds too: each member that every case states, with its form, the keywords of it that every case states alike, or as any value where they agree on none; and the members that every case requires. A member's description is no part of its form, and nor is how many items a list holds (`minItems`, `maxItems`): a later case is not held to a count that only the known cases share. A count that a page states of every case is stated on the type itself, as a deployment refusal's `reasons` is.
fn common(cases: &[Value]) -> (Map<String, Value>, Vec<Value>) {
    let members = |case: &Value| case.get("properties").and_then(Value::as_object).cloned();
    let required = |case: &Value| {
        (case.get("required").and_then(Value::as_array)).map_or_default(Clone::clone)
    };
    let first = cases.first().and_then(members).unwrap_or_default();
    let mut properties = Map::new();
    for (name, stated) in &first {
        let each: Option<Vec<Value>> = (cases.iter())
            .map(|case| members(case).and_then(|members| members.get(name).cloned()))
            .collect();
        let Some(each) = each else {
            continue;
        };
        let alike = match stated {
            Value::Object(keywords) => {
                let shared = keywords.iter().filter(|(keyword, value)| {
                    !matches!(keyword.as_str(), "description" | "minItems" | "maxItems")
                        && each
                            .iter()
                            .all(|one| one.get(keyword.as_str()) == Some(value))
                });
                Value::Object(
                    shared
                        .map(|(keyword, value)| (keyword.clone(), value.clone()))
                        .collect(),
                )
            }
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_) => {
                if each.iter().all(|one| one == stated) {
                    stated.clone()
                } else {
                    json!({})
                }
            }
        };
        properties.insert(name.clone(), alike);
    }
    let mut needed = cases.first().map_or_default(required);
    needed.retain(|name| cases.iter().all(|case| required(case).contains(name)));
    (properties, needed)
}

#[cfg(test)]
mod tests;
