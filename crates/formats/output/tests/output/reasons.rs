// SPDX-License-Identifier: Apache-2.0
//! The reasons against the API's table, and what the server answers of them.

use kinegraph_output::{MalformedFound, Reason, Reasons, generated};
use serde_json::{Value, json};

use crate::schemas::complaints_at;
use crate::tables::{quoted, table};

/// The page that states the reasons, as the repository holds it.
const API: &str = include_str!("../../../../../docs/spec/api.md");

/// A reason as one side states it: its name, status, class, who answers it and the keys of its details.
type Stated = (String, u16, String, String, Vec<String>);

/// Returns the rows of the table of reasons that `page` holds, each as the reason it states, or none where a row has another form. A key of details that a cell quotes again, as a sentence about it does, is one key, at its first quoting.
fn tabled(page: &str) -> Option<Vec<Stated>> {
    let rows = table(page, "| Reason | Status | Class |")?;
    rows.iter()
        .skip(1)
        .map(|cells| {
            let [_, name, status, class, answers, _, details, _] = cells.as_slice() else {
                return None;
            };
            Some((
                quoted(name).first()?.clone(),
                status.parse().ok()?,
                quoted(class).first()?.clone(),
                quoted(answers).first()?.clone(),
                quoted(details)
                    .into_iter()
                    .filter(|quoted| !VALUES.contains(&quoted.as_str()))
                    .fold(Vec::new(), |mut keys, key| {
                        if !keys.contains(&key) {
                            keys.push(key);
                        }
                        keys
                    }),
            ))
        })
        .collect()
}

/// The texts that a cell of details quotes as values, and not as keys: what `found` says where a body is not JSON. A text that the page quotes and that is neither a key nor named here fails the comparison until it is named.
const VALUES: [&str; 1] = [MalformedFound::NOT_JSON];

/// Returns the reasons as the type states them, in its order.
fn typed() -> Vec<Stated> {
    Reason::ALL
        .into_iter()
        .map(|reason| {
            (
                reason.name().to_owned(),
                reason.status(),
                reason.class().name().to_owned(),
                reason.answers().name().to_owned(),
                reason.details().iter().map(|&key| key.to_owned()).collect(),
            )
        })
        .collect()
}

/// The reasons are those of the API's table, in its order, each with its status, its class, who answers it and the keys of its details.
///
/// Scenario: the table of reasons of `docs/spec/api.md` §4 is read, and compared with every reason that the type lists.
///
/// Expected behavior:
/// - there are twenty;
/// - each has the name, the status, the class, who answers it and the keys of details that its row gives, in the row's order.
#[test]
fn the_reasons_are_the_apis_table() {
    let tabled = tabled(API).unwrap();

    assert_eq!(tabled.len(), 20);
    assert_eq!(typed(), tabled);
}

/// A row that the type does not state is found: another status, another class, `caller` for a reason that answers `server`, a key of details more, one with a digit among them, and a reason more.
///
/// Scenario: the page's table is planted with one change at a time, and compared with the type.
///
/// Expected behavior:
/// - each planted table differs from the type.
#[test]
fn a_planted_table_of_reasons_differs() {
    let plants = [
        ("| `forbidden` | 403 |", "| `forbidden` | 401 |"),
        (
            "| `run_live` | 409 | `refused` |",
            "| `run_live` | 409 | `transient` |",
        ),
        (
            "| `forbidden` | 403 | `refused` | `server` |",
            "| `forbidden` | 403 | `refused` | `caller` |",
        ),
        ("`limit_bytes` |", "`limit_bytes` and `kind` |"),
        (
            "`check`, the check's name",
            "`check` and `sha256`, the check's name",
        ),
        (
            "| `internal_error` |",
            "| `gone` | 410 | `not_found` | `caller` | it is gone | |\n| `internal_error` |",
        ),
    ];

    for (row, with) in plants {
        let planted = API.replacen(row, with, 1);
        assert_ne!(planted, API, "{row} is no longer on the page");
        assert_ne!(tabled(&planted), Some(typed()), "{with}");
    }
}

/// A reason is found by its name, and by nothing else.
///
/// Scenario: each reason's name is looked up, and so are a name of no reason and a name in another case.
///
/// Expected behavior:
/// - each name gives its reason;
/// - `gone` and `Forbidden` give none.
#[test]
fn a_reason_is_found_by_its_name_alone() {
    for reason in Reason::ALL {
        assert_eq!(Reason::named(reason.name()), Some(reason));
    }
    assert_eq!(Reason::named("gone"), None);
    assert_eq!(Reason::named("Forbidden"), None);
}

/// Each reason has a title and a fix of its own, each one sentence, and no fix repeats its title.
///
/// Scenario: the title and the fix of every reason are read.
///
/// Expected behavior:
/// - each opens with a capital and ends with a full stop, and holds no line feed and no full stop followed by a space;
/// - no two reasons share a title, nor a fix;
/// - no fix is its reason's title.
#[test]
fn every_reason_has_two_sentences_of_its_own() {
    let mut titles = Vec::new();
    let mut fixes = Vec::new();
    for reason in Reason::ALL {
        for sentence in [reason.title(), reason.fix()] {
            assert!(
                sentence.starts_with(|first: char| first.is_ascii_uppercase())
                    && sentence.ends_with('.')
                    && !sentence.contains('\n')
                    && !sentence.contains(". "),
                "{}: {sentence}",
                reason.name()
            );
        }
        assert_ne!(reason.title(), reason.fix(), "{}", reason.name());
        assert!(!titles.contains(&reason.title()), "{}", reason.name());
        assert!(!fixes.contains(&reason.fix()), "{}", reason.name());
        titles.push(reason.title());
        fixes.push(reason.fix());
    }
}

/// An item of the list that breaks the form of its reason's name or of a status fails the list's schema.
///
/// Scenario: the list is written as JSON, and its first item is planted with one fault at a time: a name with a capital, a name with a hyphen, a status of 200, a status of 600, and one who answers that is neither `caller` nor `server`.
///
/// Expected behavior:
/// - the list passes as written;
/// - each planted list has a complaint.
#[test]
fn a_planted_list_of_reasons_fails_its_schema() {
    let schema = "contracts/schemas/reasons.v1.json";
    let written = serde_json::to_value(Reasons::all()).unwrap();
    assert_eq!(complaints_at(schema, &written), Ok(Vec::new()));

    for (member, value) in [
        ("reason", json!("Unauthenticated")),
        ("reason", json!("unknown-route")),
        ("status", json!(200)),
        ("status", json!(600)),
        ("answers", json!("person")),
    ] {
        let mut planted = written.clone();
        planted["items"][0][member] = value;
        assert_ne!(complaints_at(schema, &planted), Ok(Vec::new()), "{planted}");
    }
}

/// The two 401s that API §3 gives, `unauthenticated` and `credential_refused`, state the challenge `Bearer`, and no other reason states one (API §4).
///
/// Scenario: every reason is asked for the challenge that a reply refusing for it carries.
///
/// Expected behavior:
/// - `unauthenticated` and `credential_refused` state `Bearer`, and each is a 401;
/// - every other reason states none, `sender_unproven`, the third 401, and `start_refused` among them.
#[test]
fn unauthenticated_and_credential_refused_state_the_bearer_challenge_and_no_other_reason_does() {
    for reason in Reason::ALL {
        let challenged = [Reason::Unauthenticated, Reason::CredentialRefused].contains(&reason);
        assert_eq!(
            reason.challenge(),
            challenged.then_some("Bearer"),
            "{}",
            reason.name()
        );
        assert!(reason.challenge().is_none() || reason.status() == 401);
    }
    assert_eq!(Reason::SenderUnproven.status(), 401);
    assert_eq!(Reason::SenderUnproven.challenge(), None);
    assert_eq!(Reason::StartRefused.challenge(), None);
}

/// The list of reasons names every reason, in the table's order, with what a problem of it says each time, and passes its schema.
///
/// Scenario: the list that `GET /v1/reasons` answers is written as JSON, and the file that the crate generates for it is read.
///
/// Expected behavior:
/// - it holds `items` alone, an item for each reason, in the type's order, the one of which no problem can be made among them;
/// - `forbidden`'s item is its name, 403, `refused`, its title, its two keys, `server` and its fix, in that order;
/// - the list passes the schema of `contracts/schemas/reasons.v1.json`;
/// - the file that the crate generates at `contracts/reasons.json` holds the list.
#[test]
fn the_list_names_every_reason_with_what_it_says() {
    let written = serde_json::to_value(Reasons::all()).unwrap();

    let items = written.as_object().unwrap();
    assert_eq!(items.keys().collect::<Vec<_>>(), ["items"]);
    let names: Vec<&str> = written["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["reason"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        Reason::ALL.map(Reason::name),
        "every reason, in order"
    );
    assert!(names.contains(&Reason::AnswerRefused.name()));
    assert_eq!(
        written["items"][6],
        json!({
            "reason": "forbidden",
            "status": 403,
            "code": "refused",
            "title": Reason::Forbidden.title(),
            "details": ["permission", "role"],
            "answers": "server",
            "fix": Reason::Forbidden.fix(),
        })
    );
    assert_eq!(
        complaints_at("contracts/schemas/reasons.v1.json", &written),
        Ok(Vec::new())
    );
    let committed = generated()
        .into_iter()
        .find(|file| file.path == "contracts/reasons.json")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&committed.text).unwrap(),
        written
    );
}
