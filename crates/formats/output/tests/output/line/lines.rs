// SPDX-License-Identifier: Apache-2.0
//! The line against the fields of command line §2, against the schema that the crate writes for it, and as it carries a server's problem.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use kinegraph_output::{
    Answers, Code, Given, LeafResult, Line, LineReason, Named, NextAction, NoFile, Outcome,
    ProblemRead, ProgramReason, ProgramRefusal, Reason, Refused, ServerAsked, Source, SpaceAsked,
    Unmade, generated,
};
use serde_json::{Map, Value, json};

use crate::line::refusals::every_refusal;
use crate::problems::{NOT_YET, written as problem};
use crate::schemas::{complaints_at, schema_at, with};
use crate::tables::{quoted, table};

/// The page that states the line, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Where the crate writes the schema of the line.
const SCHEMA: &str = "contracts/schemas/line.v1.json";

/// Returns the next action that describes the program.
fn describe() -> NextAction {
    NextAction {
        command: "kinegraph describe".to_owned(),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    }
}

/// Returns a result's line with every field that a result can hold.
fn every_result_field() -> Line {
    let given = Given {
        args: Map::from_iter([("run".to_owned(), json!("r1"))]),
        result: json!({"items": []}),
        result_cut: true,
        untrusted: true,
    };
    Line::new(
        "kinegraph runs find".to_owned(),
        Outcome::Result(given),
        vec![describe()],
    )
    .unwrap()
    .with_server(ServerAsked {
        value: "http://127.0.0.1:5463".to_owned(),
        source: Source::Default,
    })
    .with_space(SpaceAsked {
        value: "team-a".parse().unwrap(),
        source: Named::Variable,
    })
}

/// Returns a refusal's line with every field, and every part of `error`, that a refusal can hold.
fn every_refusal_field() -> Line {
    let mut refused = Refused::from(&ProgramRefusal::NoFile(NoFile {
        path: "/srv/flows/refunds.yaml".to_owned(),
    }));
    refused.args = Some(Map::new());
    refused.error.details_cut = true;
    refused.error.attempts = NonZeroU32::new(2);
    Line::new(
        "kinegraph check".to_owned(),
        Outcome::Refusal(refused),
        vec![describe()],
    )
    .unwrap()
    .with_server(ServerAsked {
        value: "http://127.0.0.1:5463".to_owned(),
        source: Source::Option,
    })
    .with_space(SpaceAsked {
        value: "team-a".parse().unwrap(),
        source: Named::Option,
    })
}

/// Returns the keys of an object, in their order.
fn keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map_or_else(Vec::new, |object| object.keys().cloned().collect())
}

/// Returns the names of the fields that the table of `page` whose header opens with `header` lists, in its order, or none where it has no such table.
fn fields(page: &str, header: &str) -> Option<Vec<String>> {
    let rows = table(page, header)?;
    rows.iter()
        .skip(1)
        .map(|cells| quoted(cells.get(1)?).first().cloned())
        .collect()
}

/// Returns the keys that a result's line and a refusal's line write, each in its order, merged into the order of the page's table where the page's order holds; or none where a line writes a key that the table lacks, or two keys out of the table's order.
fn as_tabled(tabled: &[String], lines: &[Vec<String>]) -> Option<Vec<String>> {
    for line in lines {
        let places: Vec<usize> = line
            .iter()
            .map(|key| tabled.iter().position(|field| field == key))
            .collect::<Option<_>>()?;
        if !places.is_sorted() {
            return None;
        }
    }
    Some(
        tabled
            .iter()
            .filter(|field| lines.iter().any(|line| line.contains(field)))
            .cloned()
            .collect(),
    )
}

/// The line writes the fields of §2, in the table's order, and the parts of `error` that the table of its parts gives, in that table's order.
///
/// Scenario: a result's line and a refusal's line, each with every field that it can hold, are written as JSON, and their keys are compared with the two tables of `docs/spec/cli.md` §2; then each table is planted with a row moved and with a row renamed.
///
/// Expected behavior:
/// - each line writes its keys in the table's order, `format_version` first, and the two together write every field of the table;
/// - `error` writes every part of its table, in its order;
/// - each planted table differs.
#[test]
fn the_line_writes_the_fields_of_section_2() {
    let result = serde_json::to_value(every_result_field()).unwrap();
    let refusal = serde_json::to_value(every_refusal_field()).unwrap();
    let lines = [keys(&result), keys(&refusal)];
    let parts = [keys(&refusal["error"])];
    let check = |page: &str| {
        let tabled = fields(page, "| Field | Type | Present | Meaning |")?;
        let errors = fields(page, "| Field | Type | Meaning |")?;
        Some(as_tabled(&tabled, &lines)? == tabled && as_tabled(&errors, &parts)? == errors)
    };

    assert_eq!(lines[0].first().map(String::as_str), Some("format_version"));
    assert_eq!(check(CLI), Some(true));
    for (row, with) in [
        ("| `ok` | boolean |", "| `okay` | boolean |"),
        ("| `answers` | text |", "| `answered` | text |"),
    ] {
        let planted = CLI.replacen(row, with, 1);
        assert_ne!(planted, CLI, "{row} is no longer on the page");
        assert_ne!(check(&planted), Some(true), "{with}");
    }
    for (row, before) in [
        (
            "| `fix` | text | where `ok` is `false` |",
            "| `error` | object |",
        ),
        ("| `message` | text |", "| `reason` | text |"),
    ] {
        let start = CLI.find(row).unwrap();
        let end = start + CLI.get(start..).unwrap().find('\n').unwrap() + 1;
        let moved = CLI.get(start..end).unwrap();
        let removed = format!("{}{}", CLI.get(..start).unwrap(), CLI.get(end..).unwrap());
        let planted = removed.replacen(before, &format!("{moved}{before}"), 1);
        assert_ne!(check(&planted), Some(true), "{row}");
    }
}

/// A refusal is not made without a next action, and a result is.
///
/// Scenario: a refusal and a result are each made with no next action.
///
/// Expected behavior:
/// - the refusal is not made, for want of a next action;
/// - the result is made.
#[test]
fn a_refusal_without_next_actions_is_not_made() {
    let refused = Refused::from(&ProgramRefusal::NoSpace);
    let given = Given {
        args: Map::new(),
        result: json!({}),
        result_cut: false,
        untrusted: false,
    };

    assert_eq!(
        Line::new(
            "kinegraph runs find".to_owned(),
            Outcome::Refusal(refused),
            Vec::new()
        ),
        Err(Unmade::NoNextAction)
    );
    assert!(Line::new("kinegraph".to_owned(), Outcome::Result(given), Vec::new()).is_ok());
}

/// Every line that the type writes passes its schema: a result, and a refusal of every case of the program's own, each with its reason's code, who answers it and its details.
///
/// Scenario: the two lines with every field, and a refusal's line of each case that the walk of refusals gives, are written as JSON and validated against `contracts/schemas/line.v1.json`.
///
/// Expected behavior:
/// - each passes.
#[test]
fn every_line_passes_its_schema() {
    let mut lines = vec![every_result_field(), every_refusal_field()];
    for refusal in every_refusal() {
        let refused = Refused::from(&refusal);
        lines.push(
            Line::new(
                "kinegraph".to_owned(),
                Outcome::Refusal(refused),
                vec![describe()],
            )
            .unwrap(),
        );
    }

    for line in lines {
        let written = serde_json::to_value(&line).unwrap();
        assert_eq!(complaints_at(SCHEMA, &written), Ok(Vec::new()), "{written}");
    }
}

/// A line that breaks its form or its reason's fails the schema: a result with an `error` or a `fix`, a refusal with a `result`, a refusal with no next action, another code, the other answer, `server` on `store_refused`, a key of details of another reason, and another version.
///
/// Scenario: a result's line and a refusal's line of `no_file` are written as JSON, and each is planted with one fault at a time.
///
/// Expected behavior:
/// - both pass as written;
/// - each planted line has a complaint.
#[test]
fn a_line_that_breaks_its_form_fails_its_schema() {
    let result = serde_json::to_value(every_result_field()).unwrap();
    let refusal = serde_json::to_value(every_refusal_field()).unwrap();
    let store = Refused::from(
        &every_refusal()
            .into_iter()
            .find(|refusal| refusal.reason() == ProgramReason::StoreRefused)
            .unwrap(),
    );
    let store = serde_json::to_value(
        Line::new(
            "kinegraph serve".to_owned(),
            Outcome::Refusal(store),
            vec![describe()],
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(complaints_at(SCHEMA, &result), Ok(Vec::new()));
    assert_eq!(complaints_at(SCHEMA, &refusal), Ok(Vec::new()));

    let planted = [
        with(&result, "", "error", Some(refusal["error"].clone())),
        with(&result, "", "fix", Some(json!("Do it again."))),
        with(&refusal, "", "result", Some(json!({}))),
        with(&refusal, "", "next_actions", Some(json!([]))),
        with(&refusal, "/error", "code", Some(json!("invalid_input"))),
        with(&refusal, "/error", "answers", Some(json!("server"))),
        with(&refusal, "/error", "answers", None),
        with(&store, "/error", "answers", Some(json!("server"))),
        with(&refusal, "/error/details", "path", Some(json!(7))),
        with(&refusal, "", "format_version", Some(json!(2))),
        with(&refusal, "/error", "code", Some(json!("retry"))),
    ];
    for line in planted {
        assert_ne!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
}

/// Each place that names a server or a space is one that its row of §2 gives, and a space has no default.
///
/// Scenario: the rows of `server` and `space` of `docs/spec/cli.md` §2 are read for the places that they quote after `source`, and compared with the names of `Source` and of `Named`; then the row of `space` is planted with `default`.
///
/// Expected behavior:
/// - a server's are `option`, `variable` and `default`;
/// - a space's are `option` and `variable`, and the planted row differs.
#[test]
fn each_place_is_the_one_that_section_2_gives() {
    let places = |page: &str, field: &str| -> Option<Vec<String>> {
        let rows = table(page, "| Field | Type | Present | Meaning |")?;
        let row = rows.iter().find(|cells| {
            cells
                .get(1)
                .is_some_and(|name| name == &format!("`{field}`"))
        })?;
        let meaning = row.get(4)?;
        let after = meaning.get(meaning.find("`source`")?..)?;
        Some(quoted(after).into_iter().skip(1).collect())
    };
    let sources: Vec<String> = Source::ALL
        .iter()
        .map(Source::name)
        .map(str::to_owned)
        .collect();
    let named: Vec<String> = Named::ALL
        .iter()
        .map(Named::name)
        .map(str::to_owned)
        .collect();

    assert_eq!(places(CLI, "server"), Some(sources));
    assert_eq!(places(CLI, "space"), Some(named.clone()));
    let planted = CLI.replacen(
        "gave it: `option` or `variable` |",
        "gave it: `option`, `variable` or `default` |",
        1,
    );
    assert_ne!(planted, CLI);
    assert_ne!(places(&planted, "space"), Some(named));
}

/// A server's problem is carried whole: its class as the code, its reason, its title as the message, its details and its fix, and who answers it is the one that the list of reasons gives; a reason that this build does not know is carried by its name, with no `answers`.
///
/// Scenario: a problem of every reason of which one can be made, written as a server writes it, is read and carried into a refusal's line; then a problem of a reason that no build knows is.
///
/// Expected behavior:
/// - each line's `error` holds the problem's class, reason, title and details, and `answers` of its reason, and its `fix` is the problem's;
/// - each passes the line's schema;
/// - the unknown reason is carried by its name, as `unknown`, with no `answers`, and passes the schema too.
#[test]
fn a_problem_is_carried_whole() {
    let carried = |problem: &Value| -> Value {
        let read: ProblemRead = serde_json::from_value(problem.clone()).unwrap();
        let line = Line::new(
            "kinegraph runs read".to_owned(),
            Outcome::Refusal(Refused::from(&read)),
            vec![describe()],
        )
        .unwrap();
        serde_json::to_value(line).unwrap()
    };
    let made: Vec<Reason> = Reason::ALL
        .into_iter()
        .filter(|reason| !NOT_YET.contains(reason))
        .collect();

    for reason in made {
        let problem = problem(reason).unwrap();
        let line = carried(&problem);
        let error = &line["error"];
        assert_eq!(error["code"], problem["code"], "{}", reason.name());
        assert_eq!(error["reason"], problem["reason"]);
        assert_eq!(error["message"], problem["title"]);
        assert_eq!(error["details"], problem["details"], "{}", reason.name());
        assert_eq!(error["answers"], reason.answers().name());
        assert_eq!(line["fix"], problem["fix"]);
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
    let later = with(
        &problem(Reason::RunLive).unwrap(),
        "",
        "reason",
        Some(json!("run_archived")),
    );
    let later = with(&later, "", "type", Some(json!("/v1/reasons/run_archived")));
    let line = carried(&later);
    assert_eq!(line["error"]["reason"], "run_archived");
    assert!(line["error"].get("answers").is_none());
    assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
}

/// A reason is read by its name as the program's, the API's, or one that this build does not know, and only the last has no one who answers it.
///
/// Scenario: a name of each kind is read as a line's reason.
///
/// Expected behavior:
/// - `no_file` is the program's, and answers `caller`;
/// - `forbidden` is the API's, and answers `server`;
/// - `run_archived` is unknown, and answers none.
#[test]
fn a_reason_is_read_as_whose_it_is() {
    assert_eq!(
        LineReason::named("no_file"),
        LineReason::Program(ProgramReason::NoFile)
    );
    assert_eq!(
        LineReason::named("forbidden").answers(),
        Some(Answers::Server)
    );
    assert_eq!(
        LineReason::named("no_file").answers(),
        Some(Answers::Caller)
    );
    let unknown = LineReason::named("run_archived");
    assert_eq!(unknown, LineReason::Unknown("run_archived".to_owned()));
    assert_eq!(unknown.answers(), None);
    assert_eq!(Code::from(Reason::Forbidden.class()), Code::Refused);
}

/// The lines that the page shows pass the line's schema.
///
/// Scenario: each block of JSON of `docs/spec/cli.md` that holds `format_version` is validated against `contracts/schemas/line.v1.json`.
///
/// Expected behavior:
/// - the page shows two lines, a result and a refusal;
/// - each passes.
#[test]
fn the_pages_lines_pass_the_schema() {
    let shown: Vec<Value> = CLI
        .split("```json\n")
        .skip(1)
        .filter_map(|block| serde_json::from_str(block.split("```").next()?).ok())
        .filter(|value: &Value| value.get("format_version").is_some())
        .collect();

    assert_eq!(shown.len(), 2);
    for line in shown {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
}

/// Each leaf's result names a schema that is published, and its value passes it.
///
/// Scenario: the schema that `whoami`'s reply names is looked up among the files that the crate generates, and the reply to the development identity is validated against it.
///
/// Expected behavior:
/// - the name is a file that the crate writes under `contracts/schemas/`;
/// - the reply passes it.
#[test]
fn each_leaf_result_names_a_published_schema() {
    let path = format!("contracts/schemas/{}", access::Whoami::SCHEMA);
    let reply = serde_json::to_value(access::Whoami::Development {
        deployed: BTreeSet::from(["team-a".parse().unwrap()]),
    })
    .unwrap();

    assert!(generated().iter().any(|file| file.path == path), "{path}");
    assert!(schema_at(&path).is_ok());
    assert_eq!(complaints_at(&path, &reply), Ok(Vec::new()));
}
