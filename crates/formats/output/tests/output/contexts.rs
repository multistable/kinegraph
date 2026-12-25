// SPDX-License-Identifier: Apache-2.0
//! The contexts of the answer against the map of the workspace.

use kinegraph_output::{Context, Program, generated};
use serde_json::{Value, json};
use toml::Table;

/// The map of the workspace, as the repository holds it.
const MAP: &str = include_str!("../../../../map.toml");

/// A context as one side states it: its name, and what it is about.
type Stated = (String, String);

/// Returns the contexts that `map` lists, in its order, each with the sentence of its section, or none where the map has another form.
fn mapped(map: &str) -> Option<Vec<Stated>> {
    let map: Table = map.parse().ok()?;
    let sections = map.get("context")?;
    map.get("contexts")?
        .as_array()?
        .iter()
        .map(|name| {
            let name = name.as_str()?;
            let says = sections.get(name)?.get("says")?.as_str()?;
            Some((name.to_owned(), says.to_owned()))
        })
        .collect()
}

/// Returns the contexts of the answer, in its order, each with the sentence that the generated schema gives it, or none where a context is in the one and not in the other.
fn answered() -> Option<Vec<Stated>> {
    let answer = serde_json::to_value(Program::of("1.2.3", "Apache-2.0")).ok()?;
    let describe = (generated().into_iter())
        .find(|file| file.path == "contracts/schemas/describe.v1.json")?;
    let schema: Value = serde_json::from_str(&describe.text).ok()?;
    let names = answer.get("contexts")?.as_array()?;
    let cases = schema.pointer("/$defs/Context/oneOf")?.as_array()?;
    if cases.len() != names.len() {
        return None;
    }
    names
        .iter()
        .map(|name| {
            let case = cases.iter().find(|case| case.get("const") == Some(name))?;
            let says = case.get("description")?.as_str()?;
            Some((name.as_str()?.to_owned(), says.to_owned()))
        })
        .collect()
}

/// Returns one line for each way in which the `answered` contexts and the `mapped` ones disagree.
fn disagreements(answered: &[Stated], mapped: &[Stated]) -> Vec<String> {
    let missing = |from: &[Stated], name: &str| !from.iter().any(|(other, _)| other == name);
    let mut found = Vec::new();
    for (name, says) in answered {
        match mapped.iter().find(|(other, _)| other == name) {
            None => found.push(format!("`{name}` is in the answer and not in the map")),
            Some((_, other)) if other != says => {
                found.push(format!(
                    "`{name}` is about one thing in the answer and another in the map"
                ));
            }
            Some(_) => {}
        }
    }
    for (name, _) in mapped {
        if missing(answered, name) {
            found.push(format!("`{name}` is in the map and not in the answer"));
        }
    }
    if found.is_empty() && answered != mapped {
        found.push("the answer and the map list the contexts in two orders".to_owned());
    }
    found
}

/// The answer and the map name the same contexts, in one order, and say the same of each.
///
/// Scenario: the contexts of the answer are compared with those of `crates/map.toml`.
///
/// Expected behavior:
/// - nothing disagrees;
/// - there are six.
#[test]
fn the_answer_and_the_map_agree() {
    let answered = answered().unwrap();

    assert_eq!(disagreements(&answered, &mapped(MAP).unwrap()), [""; 0]);
    assert_eq!(answered.len(), 6);
}

/// Each context's name is what the type writes.
///
/// Scenario: each context's name is compared with what serde writes of it, in the order of `Context::ALL`.
///
/// Expected behavior:
/// - the six names are the six texts written, in one order.
#[test]
fn each_context_s_name_is_what_it_writes() {
    assert_eq!(
        serde_json::to_value(Context::ALL).unwrap(),
        json!(Context::ALL.map(Context::name))
    );
}

/// A context that the answer names and the map lacks is found.
///
/// Scenario: `access` is taken out of the map's list.
///
/// Expected behavior:
/// - the one disagreement names `access`, and says that the map lacks it.
#[test]
fn a_context_that_the_map_lacks_is_found() {
    let map = planted(r#", "access"]"#, "]");

    assert_eq!(
        disagreements(&answered().unwrap(), &mapped(&map).unwrap()),
        ["`access` is in the answer and not in the map"]
    );
}

/// A context that the map lists and the answer lacks is found.
///
/// Scenario: a seventh context, `billing`, is put in the map with its section.
///
/// Expected behavior:
/// - the one disagreement names `billing`, and says that the answer lacks it.
#[test]
fn a_context_that_the_answer_lacks_is_found() {
    let map = planted(r#", "access"]"#, r#", "access", "billing"]"#)
        + "\n[context.billing]\nsays = \"What a run costs.\"\n";

    assert_eq!(
        disagreements(&answered().unwrap(), &mapped(&map).unwrap()),
        ["`billing` is in the map and not in the answer"]
    );
}

/// Two lists of the same contexts disagree where their order or a sentence differs.
///
/// Scenario: the map is planted twice: with `graphs` and `access` exchanged, and with another sentence for `runs`.
///
/// Expected behavior:
/// - the first disagrees on the order;
/// - the second disagrees on what `runs` is about.
#[test]
fn another_order_and_another_sentence_are_found() {
    let exchanged = planted(r#""graphs", "access"]"#, r#""access", "graphs"]"#);
    let reworded = planted("What happens when a graph runs.", "What is billed.");

    assert_eq!(
        disagreements(&answered().unwrap(), &mapped(&exchanged).unwrap()),
        ["the answer and the map list the contexts in two orders"]
    );
    assert_eq!(
        disagreements(&answered().unwrap(), &mapped(&reworded).unwrap()),
        ["`runs` is about one thing in the answer and another in the map"]
    );
}

/// Returns the map with its one `text` replaced by `with`.
fn planted(text: &str, with: &str) -> String {
    assert_eq!(MAP.matches(text).count(), 1, "the map holds `{text}` once");
    MAP.replace(text, with)
}
