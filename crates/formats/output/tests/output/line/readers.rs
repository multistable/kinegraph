// SPDX-License-Identifier: Apache-2.0
//! The line's schema as a reader of version 1 takes it: a line that a build of version 1 may write passes, the words and keys of a later build among them (command line §3). What no build of version 1 writes still fails: `a_line_that_breaks_its_form_fails_its_schema` holds it.

use kinegraph_output::{
    CredentialSource, CredentialUnusable, CredentialWhy, FileUnreadable, Layer, Line,
    ListenRefused, ListenWhy, Named, NextAction, ProblemRead, ProgramRefusal, Ran, Reason, Refused,
    Said, ServerAsked, ServerUnreachable, SettingRefusal, SettingsRefused, Source, SpaceAsked,
    StoreRefused, UnreachableWhy,
};
use serde_json::{Map, Value, json};

use crate::doctor::checks::not_ready;
use crate::line::aids::{Why, describe, whys};
use crate::problems::written;
use crate::schemas::{complaints_at, schema_at, with};

/// The page that states the line, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Where the crate writes the schema of the line.
const SCHEMA: &str = "contracts/schemas/line.v1.json";

/// Returns the line of `refusal`, as JSON, with no `attempts`, as `Refused::from` writes it: the whole-number test of `numbers::whole` writes its own refusal, which holds one.
pub(crate) fn refusal(refusal: &ProgramRefusal) -> Value {
    let line = Line::new(
        "kinegraph serve".to_owned(),
        Said::Refusal(Refused::from(refusal)),
        vec![describe()],
    )
    .unwrap();
    serde_json::to_value(line).unwrap()
}

/// Returns the line that carries a server's problem of `reason`, as JSON.
pub(crate) fn carried(reason: Reason) -> Value {
    let problem: ProblemRead = serde_json::from_value(written(reason).unwrap()).unwrap();
    let describe = NextAction {
        command: "kinegraph describe runs start".to_owned(),
        description: "Describe `runs start`: what it takes and what it writes.".to_owned(),
    };
    let line = Line::new(
        "kinegraph runs start".to_owned(),
        Said::Refusal(Refused::from(&problem)),
        vec![describe],
    )
    .unwrap();
    serde_json::to_value(line).unwrap()
}

/// Returns a result's line with a server and a space, as JSON.
fn result() -> Value {
    let ran = Ran {
        args: Map::new(),
        result: json!({}),
        result_cut: false,
        untrusted: false,
    };
    let line = Line::new(
        "kinegraph runs find".to_owned(),
        Said::Result(ran),
        Vec::new(),
    )
    .unwrap()
    .with_server(ServerAsked {
        value: "http://127.0.0.1:5463".to_owned(),
        source: Source::Option,
    })
    .with_space(SpaceAsked {
        value: "team-a".parse().unwrap(),
        source: Named::Variable,
    });
    serde_json::to_value(line).unwrap()
}

/// A line of `store_refused` passes the schema for each `why` that §5's table names, with the keys beside it.
///
/// Scenario: the `why` column of §5's table of a refused store is read; a line of `store_refused` is given the details of each word, each of `not_a_store`, `not_admitted`, `not_made` and `not_moved` once with each of its two keys, and `not_admitted` once more with `setting`; then `not_verified` without `host`, `not_a_store` with neither key, `not_admitted` with neither key, `not_moved` with neither `said` nor `table`, and `not_moved` without `server_version`, and without `store_version`.
///
/// Expected behavior:
/// - the words of the details are the table's, in its order;
/// - each line passes;
/// - each of the last six fails.
#[test]
fn each_why_of_the_stores_table_passes_the_schema() {
    let tabled: Vec<String> = whys(CLI).unwrap().into_iter().map(|row| row.word).collect();
    let details = [
        json!({"why": "memory"}),
        json!({"why": "not_verified", "host": "db.example"}),
        json!({"why": "not_a_store", "path": "/srv/kinegraph.db"}),
        json!({"why": "not_a_store", "schema": "kinegraph"}),
        json!({"why": "not_admitted", "sqlstate": "28000"}),
        json!({"why": "not_admitted", "path": "/srv/kinegraph.db"}),
        json!({"why": "not_admitted", "path": "/srv/kinegraph.db", "setting": "journal_mode"}),
        json!({"why": "in_use", "sqlstate": "55P03"}),
        json!({"why": "in_use"}),
        json!({"why": "other_runner"}),
        json!({"why": "not_made", "path": "/srv/kinegraph.db"}),
        json!({"why": "not_made", "schema": "kinegraph"}),
        json!({"why": "version", "server_version": 2, "store_version": 3}),
        json!({"why": "not_moved", "server_version": 2, "store_version": 1, "said": "table two already exists"}),
        json!({"why": "not_moved", "server_version": 2, "store_version": 1, "table": "child"}),
    ];
    let line = refusal(&ProgramRefusal::StoreRefused(StoreRefused::InUse));

    let mut words: Vec<String> = details
        .iter()
        .map(|one| one["why"].as_str().unwrap().to_owned())
        .collect();
    words.dedup();
    assert_eq!(words, tabled);
    for one in details {
        let planted = with(&line, "/error", "details", Some(one));
        assert_eq!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
    for one in [
        json!({"why": "not_verified"}),
        json!({"why": "not_a_store"}),
        json!({"why": "not_admitted"}),
        json!({"why": "not_moved", "server_version": 2, "store_version": 1}),
        json!({"why": "not_moved", "store_version": 1, "said": "a"}),
        json!({"why": "not_moved", "server_version": 2, "said": "a"}),
    ] {
        let planted = with(&line, "/error", "details", Some(one));
        assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
}

/// A line of version 1 that a later build writes passes the schema: a word more in each set that the page does not call closed, and a key more in a case.
///
/// Scenario: lines of the reasons that say `why` by a word, of `credential_unusable`'s `source`, of a setting's `layer`, and a result's line with a server and a space are each given a word that this build does not write; a case of `file_unreadable` and one of `store_refused` are each given a key more; and a server's `forbidden` is carried with a permission `approve` and a role `auditor`, which this build does not know.
///
/// Expected behavior:
/// - each line passes.
#[test]
fn a_later_line_of_version_1_passes_the_schema() {
    let path = "/srv/kinegraph.toml".to_owned();
    let credential = refusal(&ProgramRefusal::CredentialUnusable(CredentialUnusable {
        source: CredentialSource::File,
        why: CredentialWhy::Empty,
    }));
    let unreadable = refusal(&ProgramRefusal::FileUnreadable(FileUnreadable::Folder {
        path,
    }));
    let unreachable = refusal(&ProgramRefusal::ServerUnreachable(ServerUnreachable {
        server: "http://127.0.0.1:5463".to_owned(),
        why: UnreachableWhy::Silent,
    }));
    let listen = refusal(&ProgramRefusal::ListenRefused(ListenRefused {
        listen: "127.0.0.1:5463".to_owned(),
        why: ListenWhy::InUse,
    }));
    let store = refusal(&ProgramRefusal::StoreRefused(StoreRefused::Memory));
    let settings = refusal(&ProgramRefusal::SettingsRefused(SettingsRefused {
        count: 1,
        settings: vec![SettingRefusal::new(
            "mode",
            Layer::File,
            "Give `development` or `production`.".to_owned(),
        )],
    }));
    let result = result();
    let forbidden = with(
        &carried(Reason::Forbidden),
        "/error",
        "details",
        Some(json!({"permission": "approve", "role": "auditor"})),
    );

    let later = [
        forbidden,
        with(&credential, "/error/details", "why", Some(json!("expired"))),
        with(
            &credential,
            "/error/details",
            "source",
            Some(json!("keychain")),
        ),
        with(
            &unreadable,
            "/error/details",
            "why",
            Some(json!("too_large")),
        ),
        with(&unreadable, "/error/details", "line", Some(json!(1))),
        with(&unreachable, "/error/details", "why", Some(json!("reset"))),
        with(
            &listen,
            "/error/details",
            "why",
            Some(json!("no_such_family")),
        ),
        with(&store, "/error/details", "why", Some(json!("read_only"))),
        with(&store, "/error/details", "host", Some(json!("db.example"))),
        with(
            &settings,
            "/error/details/settings/0",
            "layer",
            Some(json!("secret_file")),
        ),
        with(&result, "/server", "source", Some(json!("config"))),
        with(&result, "/space", "source", Some(json!("file"))),
    ];

    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
}

/// The reader reads past a place that this build does not know, and keeps its word; a place that this build knows is read as itself.
///
/// Scenario: a result's line whose `server` names the place `config`, and one whose `space` names the place `file`, are read, and the first is written again; then the line with the places that this build writes is read.
///
/// Expected behavior:
/// - each of the first two is read, the place kept as a place that this build does not know, by its word;
/// - written again, the first holds `config` where it did;
/// - the line with the places that this build writes reads back as it was, its places of the set.
#[test]
fn a_place_that_this_build_does_not_know_is_read_and_kept() {
    let server = with(&result(), "/server", "source", Some(json!("config")));
    let space = with(&result(), "/space", "source", Some(json!("file")));

    let server = Line::read(&server.to_string()).unwrap();
    let space = Line::read(&space.to_string()).unwrap();
    let known = Line::read(&result().to_string()).unwrap();

    let source = server.server().map(|asked| &asked.source);
    assert!(matches!(source, Some(Source::Later(later)) if later.word() == "config"));
    let named = space.space().map(|asked| &asked.source);
    assert!(matches!(named, Some(Named::Later(later)) if later.word() == "file"));
    assert_eq!(
        serde_json::to_value(&server).unwrap()["server"]["source"],
        "config"
    );
    assert_eq!(serde_json::to_value(&known).unwrap(), result());
    assert_eq!(
        known.server().map(|asked| &asked.source),
        Some(&Source::Option)
    );
    assert_eq!(
        known.space().map(|asked| &asked.source),
        Some(&Named::Variable)
    );
}

/// Returns the schema of `store_refused`'s details, as the line's schema states them where `reason` is `store_refused`.
fn store_details(schema: &Value) -> Option<&Value> {
    match schema {
        Value::Object(object) => {
            if schema.pointer("/if/properties/reason/const") == Some(&json!("store_refused")) {
                return schema.pointer("/then/properties/details");
            }
            object.values().find_map(store_details)
        }
        Value::Array(items) => items.iter().find_map(store_details),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

/// Returns the description that the line's schema gives the case of `row`'s word: its stage, then where the row says that it is given, each link written as its text alone, as one sentence or more.
fn described(row: &Why) -> String {
    let stage = match row.stage.as_str() {
        "reaching" => "Reaching it",
        "holding" => "Holding it",
        "reading" => "Reading it",
        "any" => "At any stage",
        "holding, or any" => "Holding it, or at any stage",
        other => other,
    };
    let mut given = String::new();
    let mut rest = row.given.as_str();
    while let Some((before, after)) = rest.split_once('[') {
        let Some((text, after)) = after.split_once("](") else {
            break;
        };
        let Some((_, after)) = after.split_once(')') else {
            break;
        };
        given.push_str(before);
        given.push_str(text);
        rest = after;
    }
    given.push_str(rest);
    format!("{stage}: {given}.")
}

/// Returns whether the cell gives its first key always: it names no other key in its place, and says no "where" of it.
fn always(cell: &str, key: &str) -> bool {
    let after = cell
        .split_once(&format!("`{key}`"))
        .map_or("", |(_, after)| after);
    let said = after.split_once('`').map_or(after, |(said, _)| said);
    !cell.contains(" or `") && !said.contains("where")
}

/// The schema of `store_refused`'s details is §5's table of a refused store: its cases' words are the table's `why` column in its order, each word's case is described by its row's stage and where the row says that it is given, and states the keys that its row names beside it, and a key that a row always gives, in a cell that offers no choice of keys, is required. The keys of a row whose cell offers a choice, as `not_moved`'s does, are held by `each_why_of_the_stores_table_passes_the_schema`.
///
/// Scenario: the line's schema is read for the case of each word of `store_refused`'s `why`, and for its case of a later build, and §5's table for its `why` column, its stages, where each row is given and the keys of its last column; then, of each row whose first key is always given, a line is given the row's details without that key.
///
/// Expected behavior:
/// - the words of its cases are the table's, in its order, and its case of a later build holds a `why` that is none of them;
/// - each case's description is its row's stage, then where its row is given, each link written as its text, as the row's own words;
/// - each case states the keys of its row, and no other;
/// - each line without a key that its row always gives fails: those of `not_verified` and `version`.
#[test]
fn the_store_refused_schema_is_section_5s_table() {
    let rows = whys(CLI).unwrap();
    let schema = schema_at(SCHEMA).unwrap();
    let details = store_details(&schema).unwrap();
    let (later, known) = details["anyOf"].as_array().unwrap().split_last().unwrap();
    let cases: Vec<(&str, &Value)> = (known.iter())
        .map(|case| {
            let word = case.pointer("/properties/why/const").unwrap();
            (word.as_str().unwrap(), case)
        })
        .collect();
    let words: Vec<&str> = cases.iter().map(|(word, _)| *word).collect();
    let line = refusal(&ProgramRefusal::StoreRefused(StoreRefused::InUse));
    let given = |key: &str| {
        if key.ends_with("_version") {
            json!(2)
        } else {
            json!("a")
        }
    };
    let mut lacking = Vec::new();

    let tabled: Vec<&str> = rows.iter().map(|row| row.word.as_str()).collect();
    assert_eq!(words, tabled);
    assert_eq!(
        later.pointer("/properties/why/not/enum"),
        Some(&json!(tabled))
    );
    for (row, (word, then)) in rows.iter().zip(&cases) {
        let mut named = row.keys.clone();
        let mut stated: Vec<String> = (then["properties"].as_object().unwrap().keys())
            .filter(|key| *key != "why")
            .cloned()
            .collect();
        let first = named.first().cloned();
        named.sort();
        stated.sort();
        assert_eq!(stated, named, "{word}");
        assert_eq!(then["description"], json!(described(row)), "{word}");
        let Some(first) = first.filter(|first| always(&row.beside, first)) else {
            continue;
        };
        let mut without = json!({"why": word});
        for key in named.iter().filter(|key| **key != first) {
            without[key] = given(key);
        }
        lacking.push(word.to_owned());
        let planted = with(&line, "/error", "details", Some(without));
        assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
    assert_eq!(lacking, ["not_verified", "version"]);
}

/// A line of `not_ready` that a later build writes passes the schema: a check, an outcome and a cause of a check that was not run that this build does not know, a member more on a check, a role that this build does not know, a check that no row of this build names, with what it found under keys of its own, and a `found` on a check whose row names no keys (command line §3 item 2, §8, principals §3). What a check found is told apart by the check's `id`, so a check of a row of this build that names keys holds that row's `found`, and no other's.
///
/// Scenario: a line of `not_ready` with every check of the table is given, one at a time, the `id` `network` on its first check, the `outcome` `skipped` on its second, the `why` `timed_out` on its first, which was not run, and a member `took_ms` on its third; its last is the check `space`, passed with the role `auditor`; its second is a check `network` that passed with `found` `{"latency_ms": 3}`, and the same that failed. Then its second, `server`, whose row names no keys, holds the `found` of `build`, and its fourth, `build`, holds that of `space`.
///
/// Expected behavior:
/// - each line of a later check passes, and so does the line whose `server` holds a `found`;
/// - the line whose `build` holds another row's `found` fails.
#[test]
fn a_later_check_of_not_ready_passes_the_schema() {
    let line = refusal(&ProgramRefusal::NotReady(not_ready()));
    let checks = "/error/details/checks";
    let network = json!({"id": "network", "outcome": "passed", "found": {"latency_ms": 3}});
    let failed = json!({"id": "network", "outcome": "failed", "found": {"latency_ms": 3}, "fix": "Mend the network."});
    let space = json!({"id": "space", "outcome": "passed", "found": {"role": "auditor"}});

    let later = [
        with(
            &line,
            "/error/details/checks/0",
            "id",
            Some(json!("network")),
        ),
        with(
            &line,
            "/error/details/checks/1",
            "outcome",
            Some(json!("skipped")),
        ),
        with(
            &line,
            "/error/details/checks/0",
            "why",
            Some(json!("timed_out")),
        ),
        with(&line, "/error/details/checks/2", "took_ms", Some(json!(12))),
        with(&line, checks, "5", Some(space)),
    ];
    let server = json!({"id": "server", "outcome": "passed", "found": {"program": "1.0.0", "server": "1.0.0"}});
    let later_found = [
        with(&line, checks, "1", Some(network)),
        with(&line, checks, "1", Some(failed)),
        with(&line, checks, "1", Some(server)),
    ];
    let build = json!({"id": "build", "outcome": "passed", "found": {"role": "admin"}});
    let another_row = with(&line, checks, "3", Some(build));

    for line in later.into_iter().chain(later_found) {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
    assert_ne!(complaints_at(SCHEMA, &another_row), Ok(Vec::new()));
}

/// The line's schema keeps, of a sum that it opens under a tag, what the sum states beside its cases: a check of `not_ready` holds its `id`, whatever its outcome (command line §8).
///
/// Scenario: a line of `not_ready` whose second check has no `id` is validated against the line's schema.
///
/// Expected behavior:
/// - it is refused.
#[test]
fn a_check_of_not_ready_holds_its_id() {
    let line = refusal(&ProgramRefusal::NotReady(not_ready()));

    let planted = with(&line, "/error/details/checks/1", "id", None);

    assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()));
}
