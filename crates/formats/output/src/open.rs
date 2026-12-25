// SPDX-License-Identifier: Apache-2.0
//! A published schema of what a server or the program writes, as the contract of a reader in another language: it takes every reply, line and event of its file that a build of its version may write, as versions §2 says of a word of a set and the page of each sum says of its cases.
//!
//! Two words of the versions page are said here (versions §2, §7). A *later word* is a word that a later build of the version adds to a set that its page does not call closed, and a reader takes it as a name and reads on (versions §2). A *later case* is a case that such a build adds to a sum, and a reader takes what every case holds and reads on: of a sum under a tag, one whose tag is a later word (versions §2); of another, one that the sum's page leaves to a later build, as scenario §6 does a difference of an entry of `receipts`, and command line §8 a check whose row a later change adds.
//!
//! A later word never raises the version (API §9, command line §3 item 3). So every set of words that a reader reads is opened, by default, wherever it stands, and only the definitions of [`CLOSED`] stay as they are. A set keeps this build's words where it is stated, so that a writer in any language writes with them alone, and a reader takes a later one beside them:
//!
//! - where a reader reads a set of words, a definition or one stated in place, it takes this build's words or a later one: a text, or a whole number never below 0 and at most 9,007,199,254,740,991 where the set's words are numbers, as an edition is;
//! - a sum under a tag keeps its cases and takes a later one, which holds what [`common`] says every case holds, whose tag is a text that none of its cases holds, and which still requires its tag, so that a case of this build that is not in form is still refused; of a sum of [`LATER_HOLDS`], it requires only what its page says that a later case holds, and of a sum of [`LATER_STATES`], it states besides the member that its page gives a reader of a later case.
//!
//! A set is what a type states as a set, a `oneOf`, an `anyOf` or an `enum` of words, even of one word, as an edition's is; a constant is what a type states as one `const`, as a line's `format_version`, a sum's tag in each case and the development identity's name are, and is no set. So whether a word may grow is decided where its type is written, and the transform guesses nothing.
//!
//! Every published sum has something that tells its cases apart, and its schema says what. A sum under a tag is told apart by its tag, and is given its later case here. A sum told apart otherwise states what tells its cases apart where its type is written, with the later case of a value of it that this build does not state, and its doc says so. A sum whose cases leave no value for a later case takes none: one told apart by a boolean, as the line is by `ok`, and one whose cases take every value of what tells them apart, as what `whoami` answers is told apart by the principal. A file's root that is any of its parts is no sum of its own: each part is judged by its own definition. No other sum stands exact unless its page calls it closed, and nothing else is opened. A set or a sum is found by its shape, not by its name, so a set that a formats crate adds is open in each reply that reaches it. The transform is given the files of [`replies`](crate::generated::replies) alone, the schema of the worker's calls among them, whose replies a worker reads. What a client sends beside a reply in one of these files is left as it is, with what it alone reaches, since the build that receives it refuses a word that it does not take (versions §2). The members that no object of a reply refuses are taken out before, for the files that `replies` passes through it, by `read_past`. What this build writes is held by its Rust types, which are closed sums, and by the tests of the writer.

use std::collections::BTreeSet;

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

/// The sums under a tag whose page gives a case that holds less than every case of this build does, each with the members that a case of a later build holds and the page's sentence: a later case of each requires those alone, and states the form of every member that every case of this build holds, where it is there. This build makes no such case, so the format states none.
pub(crate) const LATER_HOLDS: [(&str, &[&str], &str); 1] = [(
    "Change",
    &["change", "workflow"],
    "A reader that does not know the word by which a change says which of the three it is (§6), its `change` (API §7.2), takes what is live from the change alone: the revision that it names, and none where it names none (deployments §7).",
)];

/// The sums under a tag whose page gives a reader of a later case a member that not every case of this build holds, each with the member, the later case's description, and the member's, which says the page's sentence: a later case of each states the member, in the form that the cases that hold it state, and does not require it. Where [`LATER_HOLDS`] says what a later case must hold, where that is less than every case holds, this says what it may state beside it.
pub(crate) const LATER_STATES: [(&str, &str, &str, &str); 1] = [(
    "Run",
    "ended_at",
    "Of a case that a later build adds: the members that every case holds, and `ended_at` where the run has ended.",
    "The instant at which the run ended, where it has ended. A reader that does not know the status reads this member: the run has ended where it is there, and is live otherwise (record §2, §3).",
)];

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
            (!words.is_empty()).then(|| (name.clone(), later_word(&words)))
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
        *schema = or_later(schema, &later_word(&stated));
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

/// Returns the later word of a set whose words are `words`: a text, or a whole number never below 0 and at most 9,007,199,254,740,991 where its words are numbers, since that is the form of its words and a later build may add any whole number that a published number may be, whose most [`state_most`] states as it does of a number of 64 bits (types §2.6).
fn later_word(words: &[(Value, Option<String>)]) -> Value {
    if words.iter().all(|(word, _)| word.is_u64()) {
        let mut later = Map::from_iter([
            ("type".to_owned(), json!("integer")),
            ("minimum".to_owned(), json!(0)),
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
            "description": "A word that a later build adds as a case of the sum, and that none of its cases holds (versions §2).",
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
mod tests {
    use serde_json::{Map, Value, json};

    use super::{LATER_CASE, LATER_STATES, later_word, opened, words};
    use crate::generated::replies;

    /// Returns the two later words: a text's and a whole number's.
    fn later_words() -> [Value; 2] {
        [
            later_word(&[(json!("word"), None)]),
            later_word(&[(json!(1), None)]),
        ]
    }

    /// Returns whether `schema` is the later case that the opening gives a sum under a tag, by its description: that of every such case, or that of a sum of [`LATER_STATES`].
    fn is_opened_case(schema: &Value) -> bool {
        let said = schema.get("description");
        said == Some(&json!(LATER_CASE))
            || (LATER_STATES.iter()).any(|(_, _, case, _)| said == Some(&json!(case)))
    }

    /// Returns whether `schema` is a sum's later case: the opening's, or one that a type states, each of whose descriptions opens as the output tests' predicate reads it.
    fn is_later_case(schema: &Value) -> bool {
        (schema.get("description").and_then(Value::as_str))
            .is_some_and(|said| said.starts_with("Of a case that a later build adds"))
    }

    /// Returns `schema` with its opening undone: each set of words that a reader reads as this build's words alone, with the description that the opening said of both, and each sum without its later case.
    fn undone(schema: &Value) -> Value {
        match schema {
            Value::Array(items) => Value::Array(items.iter().map(undone).collect()),
            Value::Object(object) => {
                let mut object: Map<String, Value> = (object.iter())
                    .map(|(keyword, member)| (keyword.clone(), undone(member)))
                    .collect();
                let cases = object.get("anyOf").and_then(Value::as_array);
                let set = cases.and_then(|cases| match cases.as_slice() {
                    [Value::Object(set), later] if later_words().contains(later) => {
                        Some(set.clone())
                    }
                    _ => None,
                });
                if let Some(mut set) = set {
                    object.remove("anyOf");
                    set.extend(object);
                    return Value::Object(set);
                }
                if let Some(Value::Array(cases)) = object.get_mut("anyOf")
                    && cases.last().is_some_and(is_opened_case)
                {
                    cases.pop();
                }
                Value::Object(object)
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => schema.clone(),
        }
    }

    /// Returns `schema` with the cases of each sum written as an `anyOf`, as the opening writes those of a sum that takes a later case.
    fn as_any_of(schema: &Value) -> Value {
        match schema {
            Value::Array(items) => Value::Array(items.iter().map(as_any_of).collect()),
            Value::Object(object) => Value::Object(
                (object.iter())
                    .map(|(keyword, member)| {
                        let keyword = if keyword == "oneOf" { "anyOf" } else { keyword };
                        (keyword.to_owned(), as_any_of(member))
                    })
                    .collect(),
            ),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => schema.clone(),
        }
    }

    /// Returns how many later words and later cases `schema` holds, the opening's and those that its types state.
    fn laters(schema: &Value) -> usize {
        let here = usize::from(later_words().contains(schema) || is_later_case(schema));
        let inside: usize = match schema {
            Value::Array(items) => items.iter().map(laters).sum(),
            Value::Object(object) => object.values().map(laters).sum(),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
        };
        here + inside
    }

    /// Each file of a reply, a line or an event is, once its opening is undone, the schema that its types give: the opening adds a later word beside each set of words that a reader reads and a later case to each sum, and changes nothing else.
    ///
    /// Scenario: the schema that its types give each file of a reply, a line or an event is opened as the generator opens it; then the opening is undone, each set's later word and each sum's later case taken out.
    ///
    /// Expected behavior:
    /// - each file is the schema that its types give, the cases of a sum written as an `anyOf` in both;
    /// - each file holds a later word or a later case, but `reasons.v1.json`, which holds no set that a reader reads but closed ones, and no sum.
    #[test]
    fn a_reply_s_file_with_its_opening_undone_is_the_schema_that_its_types_give() {
        for reply in replies() {
            let given: Value = serde_json::from_str(&reply.schema).unwrap();
            let open: Value = serde_json::from_str(&opened(&reply.schema, reply.sent)).unwrap();
            let none = reply.path.ends_with("reasons.v1.json");

            assert_eq!(
                as_any_of(&undone(&open)),
                as_any_of(&given),
                "{}",
                reply.path
            );
            assert_eq!(laters(&open) == 0, none, "{}", reply.path);
        }
    }

    /// A set gives its words where they are all texts or all whole numbers, and none where it mixes both, so that it stays closed.
    ///
    /// Scenario: three sets are read for their words: a `oneOf` of two texts, one of them described; an `enum` of two whole numbers; and a `oneOf` of a text and a whole number.
    ///
    /// Expected behavior:
    /// - the set of texts gives its two texts, in order, the first with its description;
    /// - the set of whole numbers gives its two numbers, in order;
    /// - the set that mixes a text and a number gives no word.
    #[test]
    fn a_set_of_texts_or_of_numbers_gives_its_words_and_a_mixed_one_none() {
        let texts = json!({"oneOf": [
            {"const": "pending", "description": "not yet started"},
            {"const": "running"},
        ]});
        let numbers = json!({"enum": [1, 2]});
        let mixed = json!({"oneOf": [{"const": "pending"}, {"const": 1}]});

        assert_eq!(
            words(&texts),
            vec![
                (json!("pending"), Some("not yet started".to_owned())),
                (json!("running"), None),
            ]
        );
        assert_eq!(words(&numbers), vec![(json!(1), None), (json!(2), None)]);
        assert_eq!(words(&mixed), vec![]);
    }
}
