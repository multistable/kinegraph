// SPDX-License-Identifier: Apache-2.0
//! The line's schema as a reader of version 1 takes it: a line that a build of version 1 may write passes, the words and keys of a later build among them (command line §3). What no build of version 1 writes still fails: `a_line_that_breaks_its_form_fails_its_schema` holds it.

use kinegraph_output::{
    CredentialSource, CredentialUnusable, CredentialWhy, FileUnreadable, Layer, Line,
    ListenRefused, ListenWhy, Named, NextAction, NotPassed, ProblemRead, ProgramRefusal, Ran,
    Reason, Refused, Said, ScenarioRefused, ServerAsked, ServerUnreachable, SettingRefusal,
    SettingsRefused, Source, SpaceAsked, StoreRefused, UnreachableWhy,
};
use serde_json::{Map, Value, json};

use crate::doctor::checks::not_ready;
use crate::problems::written;
use crate::schemas::{complaints_at, complaints_of_at, schema_at, with};
use crate::tables::{quoted, table};

/// The page that states the line, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Where the crate writes the schema of the line.
const SCHEMA: &str = "contracts/schemas/line.v1.json";

/// Returns the line of `refusal`, as JSON.
fn refusal(refusal: &ProgramRefusal) -> Value {
    let describe = NextAction {
        command: "kinegraph describe".to_owned(),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    };
    let line = Line::new(
        "kinegraph serve".to_owned(),
        Said::Refusal(Refused::from(refusal)),
        vec![describe],
    )
    .unwrap();
    serde_json::to_value(line).unwrap()
}

/// Returns the line that carries a server's problem of `reason`, as JSON.
fn carried(reason: Reason) -> Value {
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

/// A line of `store_refused` passes the schema for each `why` that §5's table names, with the keys beside it, those that this build does not write among them.
///
/// Scenario: the `why` column of §5's table of a refused store is read; a line of `store_refused` is given the details of each word, each of `not_admitted`, `not_made` and `not_moved` once with each of its two keys, and `not_admitted` once more with `setting`; then `not_verified` without `host`, `not_admitted` with neither key, `not_moved` with neither `said` nor `table`, and `not_moved` without `server_version`, and without `store_version`.
///
/// Expected behavior:
/// - the words of the details are the table's, in its order;
/// - each line passes;
/// - each of the last five fails.
#[test]
fn each_why_of_the_stores_table_passes_the_schema() {
    let rows = table(CLI, "| Stage | `why` |").unwrap();
    let tabled: Vec<String> = rows
        .iter()
        .skip(1)
        .map(|cells| quoted(&cells[2]).remove(0))
        .collect();
    let details = [
        json!({"why": "memory"}),
        json!({"why": "not_verified", "host": "db.example"}),
        json!({"why": "not_a_store", "path": "/srv/kinegraph.db"}),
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
    assert!(matches!(source, Some(Source::Unknown(later)) if later.word() == "config"));
    let named = space.space().map(|asked| &asked.source);
    assert!(matches!(named, Some(Named::Unknown(later)) if later.word() == "file"));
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

/// A line of a rehearsal that a later build of version 1 writes passes the schema, since scenario §6 names what this build does not write yet and does not call these sets closed: a rehearsal that stopped as `waiting`, a refusal of a scenario for a reason that this build does not know, and a difference of an entry of `receipts`.
///
/// Scenario: a line of `not_passed` is given a scenario that stopped as `waiting`, with a record; a line of `scenario_refused` is given a scenario refused as `scenario_too_large`, with a key of its own; and a difference of `/expect/receipts/0` is judged by the definition `Difference` of the line's schema.
///
/// Expected behavior:
/// - each passes.
#[test]
fn a_later_rehearsal_passes_the_schema() {
    let not_passed = refusal(&ProgramRefusal::NotPassed(NotPassed {
        passed: 0,
        not_passed: 1,
        scenarios: Vec::new(),
    }));
    let scenario_refused = refusal(&ProgramRefusal::ScenarioRefused(ScenarioRefused {
        count: 1,
        scenarios: Vec::new(),
    }));
    let waiting = json!([{"stopped": "waiting", "scenario": "s", "record": {}, "differences": []}]);
    let too_large = json!([{"reasons": [{"reason": "scenario_too_large", "bytes": 1_048_577}]}]);
    let receipts = json!({
        "at": "/expect/receipts/0",
        "expected": {"edge": "e", "receipt": "delivered"},
        "found": "refused",
    });

    let later = [
        with(&not_passed, "/error/details", "scenarios", Some(waiting)),
        with(
            &scenario_refused,
            "/error/details",
            "scenarios",
            Some(too_large),
        ),
    ];

    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
    assert_eq!(
        complaints_of_at(SCHEMA, "Difference", &receipts),
        Ok(Vec::new())
    );
}

/// A case of the line's schema takes a key that another case states, though the published format that it comes from refuses it there: a later build of version 1 may add that key to the case (command line §3).
///
/// Scenario: a line of `scenario_refused` is given a scenario refused as `document_unreadable`, with its `at` and with `findings`, a key that only `document_refused` states, which `rehearsal.v1.json` refuses beside `document_unreadable`.
///
/// Expected behavior:
/// - the line passes.
#[test]
fn a_case_takes_a_key_that_another_case_states() {
    let scenario_refused = refusal(&ProgramRefusal::ScenarioRefused(ScenarioRefused {
        count: 1,
        scenarios: Vec::new(),
    }));
    let unreadable = json!([{"reasons": [{
        "reason": "document_unreadable",
        "at": "/document",
        "findings": [],
    }]}]);

    let line = with(
        &scenario_refused,
        "/error/details",
        "scenarios",
        Some(unreadable),
    );

    assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
}

/// The kinds of store, which the last column of §5's table of a refused store names beside its keys.
const KINDS: [&str; 3] = ["memory", "sqlite", "postgres"];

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

/// Returns the keys that a cell of the table's last column names: its quoted words that are keys, never a kind of store, a setting or a database's code.
fn keys(cell: &str) -> Vec<String> {
    quoted(cell)
        .into_iter()
        .filter(|word| {
            word.chars()
                .all(|letter| letter.is_ascii_lowercase() || letter == '_')
        })
        .filter(|word| !KINDS.contains(&word.as_str()))
        .collect()
}

/// Returns whether the cell gives its first key always: it names no other key in its place, and says no "where" of it.
fn always(cell: &str, key: &str) -> bool {
    let after = cell
        .split_once(&format!("`{key}`"))
        .map_or("", |(_, after)| after);
    let said = after.split_once('`').map_or(after, |(said, _)| said);
    !cell.contains(" or `") && !said.contains("where")
}

/// The schema of `store_refused`'s details is §5's table of a refused store: its words are the table's `why` column in its order, each word's case states the keys that its row names beside it, and a key that a row always gives, in a cell that offers no choice of keys, is required. The keys of a row whose cell offers a choice, as `not_moved`'s does, are held by `each_why_of_the_stores_table_passes_the_schema`.
///
/// Scenario: the line's schema is read for the words of `store_refused`'s `why` and the case of each, and §5's table for its `why` column and the keys of its last column; then, of each row whose first key is always given, a line is given the row's details without that key.
///
/// Expected behavior:
/// - the schema's words, and the words of its cases, are the table's, in its order;
/// - each case states the keys of its row, and no other;
/// - each line without a key that its row always gives fails: those of `not_verified`, `not_a_store` and `version`.
#[test]
fn the_store_refused_schema_is_section_5s_table() {
    let rows = table(CLI, "| Stage | `why` |").unwrap();
    let schema = schema_at(SCHEMA).unwrap();
    let details = store_details(&schema).unwrap();
    let words: Vec<&str> = (details.pointer("/properties/why/examples").unwrap())
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let cases: Vec<(&str, &Value)> = (details["allOf"].as_array().unwrap().iter())
        .map(|case| {
            let word = case.pointer("/if/properties/why/const").unwrap();
            (word.as_str().unwrap(), &case["then"])
        })
        .collect();
    let line = refusal(&ProgramRefusal::StoreRefused(StoreRefused::InUse));
    let given = |key: &str| {
        if key.ends_with("_version") {
            json!(2)
        } else {
            json!("a")
        }
    };
    let mut lacking = Vec::new();

    let tabled: Vec<String> = rows
        .iter()
        .skip(1)
        .map(|cells| quoted(&cells[2]).remove(0))
        .collect();
    assert_eq!(words, tabled);
    assert_eq!(
        cases.iter().map(|(word, _)| *word).collect::<Vec<_>>(),
        tabled
    );
    for (cells, (word, then)) in rows.iter().skip(1).zip(&cases) {
        let mut named = keys(&cells[4]);
        let mut stated: Vec<String> = (then["properties"].as_object().unwrap().keys())
            .filter(|key| *key != "why")
            .cloned()
            .collect();
        let first = named.first().cloned();
        named.sort();
        stated.sort();
        assert_eq!(stated, named, "{word}");
        let Some(first) = first.filter(|first| always(&cells[4], first)) else {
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
    assert_eq!(lacking, ["not_verified", "not_a_store", "version"]);
}

/// A line of `not_ready` that a later build writes passes the schema: a check, an outcome and a cause of a check that was not run that this build does not know, a member more on a check, what a later check found, and a role that this build does not know (command line §8, principals §3).
///
/// Scenario: a line of `not_ready` with every check of the table is given, one at a time, the `id` `network` on its first check, the `outcome` `skipped` on its second, the `why` `timed_out` on its first, which was not run, and a member `took_ms` on its third; then its second check is a check `network` that passed with `found` `{"latency_ms": 3}`, and the same that failed; and its last is the check `space`, passed with the role `auditor`.
///
/// Expected behavior:
/// - each line passes.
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
        with(&line, checks, "1", Some(network)),
        with(&line, checks, "1", Some(failed)),
        with(&line, checks, "5", Some(space)),
    ];

    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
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
