// SPDX-License-Identifier: Apache-2.0
//! The committed files against the types that they are written from, and what each case of a closed set in a generated schema takes of another case's members.

use kinegraph_output::{
    Generated, deploy_schema, deployment_schema, generated, message_schema, plan_schema,
    read_schema, scenario_schema, start_schema,
};
use pointer::Pointer;

use crate::schemas::is_later_case;

/// The schema of a scenario, as the repository holds it.
const SCENARIO: &str = include_str!("../../../../../contracts/schemas/scenario.v1.json");

/// The schema of runs' call `start`, as the repository holds it.
const START: &str = include_str!("../../../../../contracts/schemas/start.v1.json");

/// The schema of runs' call `read`, as the repository holds it.
const READ: &str = include_str!("../../../../../contracts/schemas/read.v1.json");

/// The schema of runs' call `message`, as the repository holds it.
const MESSAGE: &str = include_str!("../../../../../contracts/schemas/message.v1.json");

/// The schema of releases' call `deploy`, as the repository holds it.
const DEPLOY: &str = include_str!("../../../../../contracts/schemas/deploy.v1.json");

/// The schema of releases' call `plan`, as the repository holds it.
const PLAN: &str = include_str!("../../../../../contracts/schemas/plan.v1.json");

/// The schema of releases' call `deployment`, as the repository holds it.
const DEPLOYMENT: &str = include_str!("../../../../../contracts/schemas/deployment.v1.json");

/// The schema of `describe`, as the repository holds it.
const DESCRIBE: &str = include_str!("../../../../../contracts/schemas/describe.v1.json");

/// Returns every file that the generator writes: those of this crate, and the schema of a server's settings, which their own crate gives.
fn written() -> Vec<Generated> {
    let mut files = generated();
    files.push(settings::generated());
    files
}

/// Returns the file that the crate generates for `describe`.
fn describe() -> Option<Generated> {
    (generated().into_iter()).find(|file| file.path == "contracts/schemas/describe.v1.json")
}

/// The committed schema of `describe` is what its type says now.
///
/// Scenario: the file that the crate generates is compared with the one in the repository.
///
/// Expected behavior:
/// - its path is `contracts/schemas/describe.v1.json`;
/// - the committed text is not stale.
#[test]
fn the_committed_schema_is_what_the_type_says() {
    let file = describe().unwrap();

    assert_eq!(file.path, "contracts/schemas/describe.v1.json");
    assert!(
        !file.stale(Some(DESCRIBE)),
        "run `cargo run --package kinegraph-output --example schemas`, and commit what it writes"
    );
}

/// A schema that was edited by hand, or left behind by a change of its type, is stale.
///
/// Scenario: the committed schema is planted with one fault at a time: a field's name changed, the last line feed lost, and no file at all.
///
/// Expected behavior:
/// - each is stale.
#[test]
fn a_planted_schema_is_stale() {
    let file = describe().unwrap();
    let renamed = DESCRIBE.replace("\"version\"", "\"release\"");
    assert_ne!(renamed, DESCRIBE);

    assert!(file.stale(Some(&renamed)));
    assert!(file.stale(Some(DESCRIBE.trim_end())));
    assert!(file.stale(None));
}

/// Every committed file is what its type says now, and each lies under `contracts/`.
///
/// Scenario: each file that the generator writes is compared with the one at its path in the repository.
///
/// Expected behavior:
/// - the files are those of the list below, in its order, each under `contracts/`;
/// - no committed file is stale.
#[test]
fn every_committed_file_is_what_its_type_says() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let files = written();

    let paths: Vec<_> = files.iter().map(|file| file.path).collect();
    assert_eq!(
        paths,
        [
            "contracts/schemas/deploy.v1.json",
            "contracts/schemas/deployment.v1.json",
            "contracts/schemas/describe.v1.json",
            "contracts/schemas/doctor.v1.json",
            "contracts/schemas/document.v1.json",
            "contracts/schemas/leaf.v1.json",
            "contracts/schemas/line.v1.json",
            "contracts/schemas/lock.v1.json",
            "contracts/schemas/manifest.v1.json",
            "contracts/schemas/message.v1.json",
            "contracts/schemas/plan.v1.json",
            "contracts/schemas/problem.v1.json",
            "contracts/schemas/read.v1.json",
            "contracts/schemas/reasons.v1.json",
            "contracts/schemas/record.v1.json",
            "contracts/schemas/rehearsal.v1.json",
            "contracts/schemas/results.v1.json",
            "contracts/schemas/scenario.v1.json",
            "contracts/schemas/start.v1.json",
            "contracts/schemas/whoami.v1.json",
            "contracts/schemas/worker.v1.json",
            "contracts/reasons.json",
            "contracts/rules.json",
            "contracts/schemas/settings.v1.json",
        ]
    );
    for file in files {
        let committed = std::fs::read_to_string(root.join(file.path)).ok();
        assert!(
            !file.stale(committed.as_deref()),
            "{} is stale: run `cargo run --package kinegraph-output --example schemas`, and commit what it writes",
            file.path
        );
    }
}

/// Returns the pointers, from `at` down, at which a schema holds the keyword `format`.
fn formats(schema: &serde_json::Value, at: &Pointer) -> Vec<Pointer> {
    match schema {
        serde_json::Value::Object(object) => object
            .iter()
            .flat_map(|(key, value)| {
                let here = at.key(key);
                let mut found = formats(value, &here);
                if key == "format" && value.is_string() {
                    found.push(here);
                }
                found
            })
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| formats(item, &at.index(index)))
            .collect(),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => Vec::new(),
    }
}

/// Returns the pointers, from `at` down, at which a file's value holds a text with a mark of a doc comment's example: a fence, of backticks or of tildes, wherever it stands; a line that opens with four spaces or a tab, as an indented block does; or the heading of the examples, `# Example` or `# Examples`.
fn examples(value: &serde_json::Value, at: &Pointer) -> Vec<Pointer> {
    match value {
        serde_json::Value::String(text) => {
            let fenced = text.contains("```") || text.contains("~~~");
            let marked = text.lines().any(|line| {
                line.starts_with("    ") || line.starts_with('\t') || line.starts_with("# Example")
            });
            if fenced || marked {
                vec![at.clone()]
            } else {
                Vec::new()
            }
        }
        serde_json::Value::Object(object) => object
            .iter()
            .flat_map(|(key, member)| examples(member, &at.key(key)))
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| examples(item, &at.index(index)))
            .collect(),
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
            Vec::new()
        }
    }
}

/// No generated file carries an example of a doc comment, which a type's own doc comment would bring into the description that its schema states.
///
/// Scenario: every text of every file that the generator writes is read for the marks of a doc comment's example: a fence, of backticks or of tildes, wherever it stands; a line that opens with four spaces or a tab; and the heading `# Example` or `# Examples`. Then five descriptions are read the same way, each with one mark alone: a fence of backticks, a fence of tildes, an indented block, the heading, and a fence inside a list's item.
///
/// Expected behavior:
/// - no file holds a mark;
/// - each of the five is found, at its place.
#[test]
fn no_generated_file_holds_an_example_of_a_doc_comment() {
    for file in written() {
        let value: serde_json::Value = serde_json::from_str(&file.text).unwrap();

        assert_eq!(
            examples(&value, &Pointer::root()),
            Vec::<Pointer>::new(),
            "{}: move the example off the type's own doc comment, to a method's or to its module's",
            file.path
        );
    }

    let described = |text: &str| {
        let schema = serde_json::json!({"$defs": {"A": {"description": text}}});
        examples(&schema, &Pointer::root())
    };
    for planted in [
        "Why.\n\n```\nlet one = 1;\n```",
        "Why.\n\n~~~\nlet one = 1;\n~~~",
        "Why.\n\n    let one = 1;",
        "Why.\n\n# Example\n\nSee the module.",
        "Why.\n\n1. ```\n   let one = 1;\n   ```",
    ] {
        assert_eq!(
            described(planted),
            [Pointer::root().key("$defs").key("A").key("description")],
            "{planted}"
        );
    }
}

/// No generated schema asserts a `format`, which the engine never asserts.
///
/// Scenario: every schema that the generator writes is searched for the keyword `format`.
///
/// Expected behavior:
/// - no schema holds it, at any depth.
#[test]
fn no_schema_asserts_a_format() {
    for file in written() {
        let schema: serde_json::Value = serde_json::from_str(&file.text).unwrap();

        assert_eq!(
            formats(&schema, &Pointer::root()),
            Vec::<Pointer>::new(),
            "{}",
            file.path
        );
    }
}

/// The schema that a scenario is held to as a rehearsal reads it is the one that its committed file states.
///
/// Scenario: `scenario_schema` is read, and the committed `contracts/schemas/scenario.v1.json` is parsed as JSON.
///
/// Expected behavior:
/// - the two are the same value.
#[test]
fn a_scenario_is_read_against_the_schema_that_its_file_states() {
    let committed: serde_json::Value = serde_json::from_str(SCENARIO).unwrap();
    assert_eq!(scenario_schema(), committed);
}

/// The schemas that the bodies of runs' calls `start`, `read` and `message`, and of releases' calls `deploy`, `plan` and `deployment`, are held to as a server reads them are the ones that their committed files state.
///
/// Scenario: `start_schema`, `read_schema`, `message_schema`, `deploy_schema`, `plan_schema` and `deployment_schema` are read, and the committed `contracts/schemas/start.v1.json`, `contracts/schemas/read.v1.json`, `contracts/schemas/message.v1.json`, `contracts/schemas/deploy.v1.json`, `contracts/schemas/plan.v1.json` and `contracts/schemas/deployment.v1.json` are parsed as JSON.
///
/// Expected behavior:
/// - each is the same value as its file.
#[test]
fn a_call_s_body_is_read_against_the_schema_that_its_file_states() {
    for (schema, committed) in [
        (start_schema(), START),
        (read_schema(), READ),
        (message_schema(), MESSAGE),
        (deploy_schema(), DEPLOY),
        (plan_schema(), PLAN),
        (deployment_schema(), DEPLOYMENT),
    ] {
        let committed: serde_json::Value = serde_json::from_str(committed).unwrap();
        assert_eq!(schema, committed);
    }
}

/// What a set's cases take of each other's members: the pointer of each `oneOf` or `anyOf` judged, with each case, by its pointer, and each member that the case takes though another case holds it and the case does not.
type Taken = Vec<(Pointer, Vec<(Pointer, String)>)>;

/// Returns the members that `case` holds: those that its `properties` give a schema other than `false`.
fn held(case: &serde_json::Value) -> Vec<&str> {
    let properties = case
        .get("properties")
        .and_then(serde_json::Value::as_object);
    (properties.into_iter().flatten())
        .filter(|(_, schema)| **schema != serde_json::Value::Bool(false))
        .map(|(member, _)| member.as_str())
        .collect()
}

/// Returns whether `case` refuses `member`: its `properties` give it `false`, or it states `additionalProperties: false`.
fn refuses(case: &serde_json::Value, member: &str) -> bool {
    case.pointer(&format!(
        "/properties/{}",
        member.replace('~', "~0").replace('/', "~1")
    )) == Some(&serde_json::Value::Bool(false))
        || case.get("additionalProperties") == Some(&serde_json::Value::Bool(false))
}

/// Returns the cases of the set that `object` states, with the keyword that lists them: those of a `oneOf`, or those of an `anyOf` whose last case is the one that the opening adds for a later build and of which a case refuses a member, that case left out, as it holds only what every case holds. The cases of a protocol's file refuse no member, and are not judged.
fn known_cases(
    object: &serde_json::Map<String, serde_json::Value>,
) -> Option<(&'static str, &[serde_json::Value])> {
    if let Some(serde_json::Value::Array(cases)) = object.get("oneOf") {
        return Some(("oneOf", cases));
    }
    let cases = object.get("anyOf").and_then(serde_json::Value::as_array)?;
    let (last, known) = cases.split_last()?;
    let refusing = (known.iter()).any(|case| {
        let members = case
            .get("properties")
            .and_then(serde_json::Value::as_object);
        (members.into_iter().flatten()).any(|(member, _)| refuses(case, member))
    });
    (is_later_case(last) && refusing).then_some(("anyOf", known))
}

/// Returns, from `at` down, each `oneOf`, and each `anyOf` of a sum that takes a later build's case, that lists at least two cases holding members under different names, by the pointer of the schema that it stands in, with each of its cases that takes a member that another case holds and it does not: the case's pointer and the member.
fn taken(schema: &serde_json::Value, at: &Pointer) -> Taken {
    match schema {
        serde_json::Value::Object(object) => {
            let mut found = Vec::new();
            if let Some((keyword, cases)) = known_cases(object) {
                let every: Vec<Vec<&str>> = cases.iter().map(held).collect();
                let mut holding = every.iter().filter(|own| !own.is_empty());
                let first = holding.next();
                if first.is_some_and(|first| holding.any(|own| own != first)) {
                    let mut takes = Vec::new();
                    for (index, (case, own)) in cases.iter().zip(&every).enumerate() {
                        let others = every
                            .iter()
                            .flatten()
                            .filter(|member| !own.contains(member));
                        for member in others {
                            let pair = (at.key(keyword).index(index), (*member).to_owned());
                            if !refuses(case, member) && !takes.contains(&pair) {
                                takes.push(pair);
                            }
                        }
                    }
                    found.push((at.clone(), takes));
                }
            }
            for (key, value) in object {
                found.extend(taken(value, &at.key(key)));
            }
            found
        }
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| taken(item, &at.index(index)))
            .collect(),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => Vec::new(),
    }
}

/// No case of a set in a generated schema takes a member that another case holds and it does not: a set written as a `oneOf` of its cases, or as the `anyOf` of a sum that takes a later build's case, refuses, in each of this build's cases, every member that another case holds and it does not, as `own_members_only` or `deny_unknown_fields` makes it do. The later case holds only what every case holds, and is not judged; any other `anyOf` is not walked.
///
/// A case holds a member where its `properties` give the member a schema other than `false`: a member given `false` is one that the case refuses, so a set whose cases are already closed is still seen as one whose cases differ. A case refuses a member where its `properties` give it `false`, or where it states `additionalProperties: false`. A case with no `properties` of its own, a `$ref` or an `allOf`, is held to this like any other. A file is a schema where it states `$schema`.
///
/// The files of a protocol state no such set, since each of their cases reads past a member that it does not hold (`no_file_of_a_protocol_states_a_member_as_refused`), but a sum whose cases are told apart by the members that each holds, as what `describe` gives is, does.
///
/// Scenario: every schema that the crate generates is walked, each `oneOf` that lists at least two cases holding members under different names is judged, and the cases of each are read for a member that another case holds and they neither hold nor refuse. Then `leaf.v1.json` is planted with one fault: the second case of `Described`, a leaf, loses the `false` of `program`. Then a sum of a later build's case is walked alone: an `anyOf` of a job, which holds `node` and refuses `name`, a timer, which holds `name` and does not refuse `node`, told apart by `open`, and a later case.
///
/// Expected behavior:
/// - the walk judges `Described` of `leaf.v1.json`;
/// - no case of any judged set takes another case's member;
/// - with the fault planted, the walk names the second case of `Described` and the member `program`, and nothing else;
/// - of the sum walked alone, it names the timer and the member `node`, and nothing else.
#[test]
fn no_case_of_a_generated_schema_takes_another_case_s_member() {
    let schemas: Vec<(&str, serde_json::Value)> = generated()
        .into_iter()
        .map(|file| {
            let value = serde_json::from_str::<serde_json::Value>(&file.text).unwrap();
            (file.path, value)
        })
        .filter(|(_, value)| value.get("$schema").is_some())
        .collect();
    let judged = |path: &str| -> Vec<Pointer> {
        let (_, schema) = schemas.iter().find(|(named, _)| *named == path).unwrap();
        taken(schema, &Pointer::root())
            .into_iter()
            .map(|(at, _)| at)
            .collect()
    };
    let definition = |name: &str| Pointer::root().key("$defs").key(name);

    assert!(judged("contracts/schemas/leaf.v1.json").contains(&definition("Described")));
    for (path, schema) in &schemas {
        let taking: Taken = taken(schema, &Pointer::root())
            .into_iter()
            .filter(|(_, takes)| !takes.is_empty())
            .collect();
        assert_eq!(taking, Taken::new(), "{path}");
    }

    let (_, leaf) = schemas
        .iter()
        .find(|(path, _)| *path == "contracts/schemas/leaf.v1.json")
        .unwrap();
    let mut planted = leaf.clone();
    let at = "/$defs/Described/oneOf/1/properties";
    let properties = planted.pointer_mut(at).unwrap().as_object_mut().unwrap();
    assert_eq!(
        properties.remove("program"),
        Some(serde_json::Value::Bool(false))
    );
    let taking: Vec<(Pointer, String)> = taken(&planted, &Pointer::root())
        .into_iter()
        .flat_map(|(_, takes)| takes)
        .collect();
    let case = definition("Described").key("oneOf").index(1);
    assert_eq!(taking, [(case, "program".to_owned())]);

    let job =
        serde_json::json!({"properties": {"open": {"const": "job"}, "node": {}, "name": false}});
    let timer = serde_json::json!({"properties": {"open": {"const": "timer"}, "name": {}}});
    let later =
        serde_json::json!({"description": "Of a case that a later build adds: its `open`."});
    let sum = serde_json::json!({"anyOf": [job, timer, later]});
    let taking: Vec<(Pointer, String)> = taken(&sum, &Pointer::root())
        .into_iter()
        .flat_map(|(_, takes)| takes)
        .collect();
    let timer = Pointer::root().key("anyOf").index(1);
    assert_eq!(taking, [(timer, "node".to_owned())]);
}

/// Returns the names of the definitions of `schema` that end in a digit.
fn numbered(schema: &serde_json::Value) -> Vec<String> {
    let definitions = schema.get("$defs").and_then(serde_json::Value::as_object);
    definitions.map_or_default(|definitions| {
        (definitions.keys())
            .filter(|name| name.ends_with(|letter: char| letter.is_ascii_digit()))
            .cloned()
            .collect()
    })
}

/// No definition of a published schema carries a number: the generator numbers a type whose name another type already took in the same file, so a number is a name that no page gives, and a definition that a reader takes by its name means something else.
///
/// Scenario: the definitions of every file that the generator writes are read; then a schema with the definitions `Check` and `Check2` is read.
///
/// Expected behavior:
/// - no definition's name ends in a digit;
/// - of the planted schema, `Check2` is named.
#[test]
fn no_published_definition_carries_a_number() {
    for file in written() {
        let schema: serde_json::Value = serde_json::from_str(&file.text).unwrap();
        assert_eq!(numbered(&schema), Vec::<String>::new(), "{}", file.path);
    }
    let planted = serde_json::json!({"$defs": {"Check": {}, "Check2": {}}});
    assert_eq!(numbered(&planted), ["Check2"]);
}
