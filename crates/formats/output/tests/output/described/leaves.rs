// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives against the tables of command line §7, and against the schema that the crate writes for a leaf; and each leaf's result against the schema that it names.

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};

use access::Whoami;
use kinegraph_output::{
    Asks, CutRecord, CutRun, Described, Effect, EventName, FirstWord, Group, Lasting, Leaf,
    LeafDescription, LeafError, LeafResult, Listing, Migrated, NoneFailed, NotALeaf, Program,
    ProgramReason, ReadResult, Reason, ResultSchema, Version, generated,
};
use serde_json::{Map, Value, json};

use crate::doctor::checks::none_failed;
use crate::line::aids::keys;
use crate::schemas::{complaints_at, complaints_of_at, schema_at, with};
use crate::tables::{quoted, table};

/// The page that states what `describe` gives, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Where the crate writes the schema of a leaf's description.
const SCHEMA: &str = "contracts/schemas/leaf.v1.json";

/// The fields of the program's table that the program's description does not hold yet: they join it with the server that answers them.
const NOT_YET: [&str; 4] = ["editions", "store", "leaves", "options"];

/// Returns `access whoami`, a leaf that asks a server and finishes, with every field that such a leaf holds: among its options, `out`, which states no effect, and `watch`, which does more than the leaf.
fn whoami() -> Leaf {
    Leaf {
        path: "access whoami".to_owned(),
        description: "Say who the credential is, and its role in each space.".to_owned(),
        template: "kinegraph access whoami".to_owned(),
        parameters: json!({"type": "object", "properties": {"out": {"type": "string"}, "watch": {"type": "boolean", "x-effect": "write"}}})
            .as_object()
            .cloned()
            .unwrap(),
        examples: vec!["kinegraph access whoami".to_owned()],
        effect: Effect::Read,
        untrusted: true,
        asks: Asks::Server {
            permissions: Vec::new(),
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<Whoami>(),
            timeout_seconds: NonZeroU32::new(60).unwrap(),
        },
        errors: vec![
            LeafError::Program(ProgramReason::ServerUnreachable),
            LeafError::Server(Reason::CredentialRefused),
        ],
    }
}

/// Returns `serve`, a leaf that asks no server and stays.
pub(super) fn serve() -> Leaf {
    Leaf {
        path: "serve".to_owned(),
        description: "Start a server.".to_owned(),
        template: "kinegraph serve [--config <file>]".to_owned(),
        parameters: Map::new(),
        examples: Vec::new(),
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Stays {
            events: BTreeSet::from([EventName::Ready, EventName::Heartbeat, EventName::End]),
        },
        errors: vec![LeafError::Program(ProgramReason::ListenRefused)],
    }
}

/// Returns the fields of the §7 table whose header follows `heading`, each word of the first column in backticks.
fn fields(heading: &str) -> Vec<String> {
    let after = CLI.split(heading).nth(1).unwrap();
    let rows = table(after, "| Field | Meaning |").unwrap();
    rows.iter()
        .skip(1)
        .flat_map(|cells| quoted(&cells[1]))
        .collect()
}

/// Returns the cell of §7's leaf table in the row of `field`.
fn meaning(field: &str) -> String {
    let after = CLI.split("A leaf, under `leaf`:").nth(1).unwrap();
    let rows = table(after, "| Field | Meaning |").unwrap();
    rows.into_iter()
        .find(|cells| cells[1] == format!("`{field}`"))
        .map(|cells| cells[2].clone())
        .unwrap()
}

/// A leaf's description writes the fields of §7's table, in its order, and a field that the table gives "where" something holds only where it does.
///
/// Scenario: a leaf that asks a server and finishes, and one that asks none and stays, are written, and their keys are compared with the first column of §7's leaf table.
///
/// Expected behavior:
/// - the first writes every field but `events`, in the table's order;
/// - the second writes every field but `result`, `untrusted` and `timeout_seconds`, in the table's order.
#[test]
fn a_leafs_fields_are_section_7s() {
    let table = fields("A leaf, under `leaf`:");
    let but = |left_out: &[&str]| -> Vec<String> {
        (table.iter())
            .filter(|field| !left_out.contains(&field.as_str()))
            .cloned()
            .collect()
    };

    let finishes = keys(&LeafDescription::new(whoami()).unwrap());
    let stays = keys(&LeafDescription::new(serve()).unwrap());

    assert_eq!(finishes, but(&["events"]));
    assert_eq!(stays, but(&["result", "untrusted", "timeout_seconds"]));
}

/// A leaf's description writes the values of §7's rows for whether the leaf asks a server and whether it stays: `server`, `stays`, `permissions`, and `events` of a leaf that stays, `result` and `timeout_seconds` of one that does not.
///
/// Scenario: a leaf that asks a server and finishes, and one that asks none and stays, are written.
///
/// Expected behavior:
/// - the first writes `server` `true`, `stays` `false`, its permissions, none as `whoami` needs none, its result's schema and its time, and no `events`;
/// - the second writes `server` `false`, `stays` `true`, no permission, its three events, and neither `result` nor `timeout_seconds`.
#[test]
fn a_leaf_writes_whether_it_asks_a_server_and_whether_it_stays() {
    let finishes = serde_json::to_value(LeafDescription::new(whoami()).unwrap()).unwrap();
    let stays = serde_json::to_value(LeafDescription::new(serve()).unwrap()).unwrap();

    assert_eq!(
        (
            &finishes["server"],
            &finishes["stays"],
            &finishes["permissions"]
        ),
        (&json!(true), &json!(false), &json!([]))
    );
    assert_eq!(
        (
            &finishes["result"],
            &finishes["timeout_seconds"],
            finishes.get("events")
        ),
        (&json!("whoami.v1.json"), &json!(60), None)
    );
    assert_eq!(
        (&stays["server"], &stays["stays"], &stays["permissions"]),
        (&json!(false), &json!(true), &json!([]))
    );
    assert_eq!(stays["events"], json!(["ready", "heartbeat", "end"]));
    assert_eq!(
        (stays.get("result"), stays.get("timeout_seconds")),
        (None, None)
    );
}

/// The program's description writes the fields of §7's table that a server answers today, in its order.
///
/// Scenario: the program's description is written, and its keys are compared with the first column of §7's program table.
///
/// Expected behavior:
/// - it writes every field of the table but `editions`, `store`, `leaves` and `options`, in the table's order;
/// - those four are each a field of the table, so that one taken off the page is seen here.
#[test]
fn the_programs_fields_are_section_7s() {
    let table = fields("The program, under `program`:");

    let written = keys(&Program::of("1.2.3", "Apache-2.0"));

    let today: Vec<String> = (table.iter())
        .filter(|field| !NOT_YET.contains(&field.as_str()))
        .cloned()
        .collect();
    assert_eq!(written, today);
    for field in NOT_YET {
        assert!(table.iter().any(|named| named == field), "{field}");
    }
}

/// A leaf's description is made only as §7 says of each field.
///
/// Scenario: a leaf is given, one fault at a time, a path with a capital letter, a path with two spaces, four examples, events without `end` though it stays, an option whose `x-effect` is `read` on a leaf whose effect is `read`, an option whose `x-effect` is no effect, an option `out` that states `write`, the effect `destructive` with an example that holds `--yes`, events without `ready` though it stays, and an option whose `x-effect` is `write` on a leaf whose effect is `destructive`.
///
/// Then a leaf whose effect is `write` is given an example that holds `--yes`, which §7 forbids of a destructive leaf alone.
///
/// Expected behavior:
/// - each is refused, for its own fault;
/// - the leaf whose effect is `write` is made with its example;
/// - the effects are §7's three, from the least to the most, and its row names `x-effect` as the keyword of an option's own.
#[test]
fn a_leaf_is_made_only_as_section_7_says() {
    let faults: [(Fault, NotALeaf); 10] = [
        (
            |leaf| leaf.path = "access Whoami".to_owned(),
            NotALeaf::Path,
        ),
        (
            |leaf| leaf.path = "access  whoami".to_owned(),
            NotALeaf::Path,
        ),
        (
            |leaf| leaf.examples = vec![String::new(); 4],
            NotALeaf::Examples,
        ),
        (
            |leaf| {
                leaf.lasting = Lasting::Stays {
                    events: BTreeSet::from([EventName::Ready, EventName::Heartbeat]),
                };
            },
            NotALeaf::Events,
        ),
        (
            |leaf| leaf.parameters = option_of("read"),
            NotALeaf::OptionEffect("to".to_owned()),
        ),
        (
            |leaf| leaf.parameters = option_of("signal"),
            NotALeaf::OptionEffect("to".to_owned()),
        ),
        (
            |leaf| {
                let out = json!({"properties": {"out": {"type": "string", "x-effect": "write"}}});
                leaf.parameters = out.as_object().cloned().unwrap();
            },
            NotALeaf::OptionEffect("out".to_owned()),
        ),
        (
            |leaf| {
                leaf.effect = Effect::Destructive;
                leaf.parameters = Map::new();
                leaf.examples = vec!["kinegraph runs delete r1 --yes".to_owned()];
            },
            NotALeaf::ExampleConfirms,
        ),
        (
            |leaf| {
                leaf.lasting = Lasting::Stays {
                    events: BTreeSet::from([EventName::Heartbeat, EventName::End]),
                };
            },
            NotALeaf::Events,
        ),
        (
            |leaf| {
                leaf.effect = Effect::Destructive;
                leaf.parameters = option_of("write");
            },
            NotALeaf::OptionEffect("to".to_owned()),
        ),
    ];

    for (fault, refused) in faults {
        let mut leaf = whoami();
        fault(&mut leaf);
        assert_eq!(LeafDescription::new(leaf), Err(refused));
    }
    let mut writes = whoami();
    writes.parameters = option_of("destructive");
    assert!(LeafDescription::new(writes).is_ok());
    let mut confirms = whoami();
    confirms.effect = Effect::Write;
    confirms.parameters = Map::new();
    confirms.examples = vec!["kinegraph runs label r1 --yes".to_owned()];
    assert!(LeafDescription::new(confirms).is_ok());
    let effect = meaning("effect");
    let first = effect.split(". ").next().unwrap();
    let named: Vec<&str> = Effect::ALL.into_iter().map(Effect::name).collect();
    assert_eq!(quoted(first)[..], named[..]);
    assert!(quoted(&effect).iter().any(|word| word == Effect::KEYWORD));
}

/// The events of a leaf that stays are a set, written in the order in which the page lists them, and the schema refuses an event named twice.
///
/// Scenario: a leaf that stays is given its events as `end`, `ready` and `heartbeat`, and written; then its description is given the events `ready`, `end` and `ready`.
///
/// Expected behavior:
/// - it writes `ready`, `heartbeat` and `end`, in that order;
/// - the schema refuses the events with `ready` twice.
#[test]
fn a_leafs_events_are_a_set_in_the_pages_order() {
    let mut leaf = serve();
    leaf.lasting = Lasting::Stays {
        events: BTreeSet::from([EventName::End, EventName::Ready, EventName::Heartbeat]),
    };

    let written = serde_json::to_value(LeafDescription::new(leaf).unwrap()).unwrap();

    assert_eq!(written["events"], json!(["ready", "heartbeat", "end"]));
    let twice = with(
        &written,
        "",
        "events",
        Some(json!(["ready", "end", "ready"])),
    );
    assert_ne!(complaints_at(SCHEMA, &twice), Ok(Vec::new()));
}

/// A fault that a test plants in a leaf.
type Fault = fn(&mut Leaf);

/// Returns `parameters` with one option, `to`, whose schema states `effect` as its own.
fn option_of(effect: &str) -> Map<String, Value> {
    json!({"properties": {"to": {"type": "string", "x-effect": effect}}})
        .as_object()
        .cloned()
        .unwrap()
}

/// A leaf's errors write each reason with its parts in the order of §7's row, each the reason's own.
///
/// Scenario: one of the program's reasons and one of the API's are written as a leaf's errors, and the parts that §7's `errors` row names are read.
///
/// Expected behavior:
/// - the row names `reason`, `code`, `answers`, `exit` and `fix`, in that order, and each error writes those keys in it;
/// - each writes its reason's code, who answers it, the code's exit class and its reason's fix.
#[test]
fn a_leaf_error_is_its_reasons() {
    let row = meaning("errors");
    let parts = quoted(row.split(". ").next().unwrap());
    let errors = [
        LeafError::Program(ProgramReason::ServerUnverified),
        LeafError::Server(Reason::Forbidden),
    ];

    let written: Vec<Value> = errors
        .iter()
        .map(|error| serde_json::to_value(error).unwrap())
        .collect();

    assert_eq!(parts, ["reason", "code", "answers", "exit", "fix"]);
    for (error, written) in errors.iter().zip(&written) {
        assert_eq!(keys(error), parts);
        assert_eq!(
            written,
            &json!({
                "reason": error.name(),
                "code": error.code().name(),
                "answers": error.answers().name(),
                "exit": error.code().exit_class(),
                "fix": error.fix(),
            })
        );
    }
    assert_eq!(written[0]["answers"], "server");
    assert_eq!(written[1]["exit"], 4);
}

/// Each leaf's description passes the schema that the crate writes for it, and what `describe` gives passes its definition in each of the three answers of command line §7: `program`; `leaf`, with `senses` beside it; and `senses` alone. The schema reads past a member that a later build of version 1 may add to a leaf of either kind, a `result` and a `timeout_seconds` beside a leaf that stays and `events` beside one that does not; it refuses a fourth example, a path that is no path, an effect that is none of the three, which the page calls closed, a leaf without what §7 asks of a leaf that stays, or of one that does not, a permission of one that asks no server, and what `describe` gives holding both `program` and `leaf`, with a leaf out of form, or out of form.
///
/// Scenario: the two leaves of the test are validated against `leaf.v1.json`, and each, and the program, under the name of what it describes, against `Described`, and so are a leaf with the senses of its words beside it, and senses alone; then the leaf that stays is given a `result` and a `timeout_seconds`, and the leaf that does not stay is given `events`; then a leaf is given a fourth example, another a path with a capital letter, and another the effect `archive`; then the leaf that does not stay, given `events`, loses its `result`, and the leaf that asks no server is given a permission; then the leaf that stays loses its `events`, and is given `heartbeat` alone as its events, and the leaf that does not stay loses its `result`, and then its `timeout_seconds`. Then `Described` is given the program and a leaf together, a leaf with senses and the program beside them, a leaf with senses whose effect is `archive`, a program that is a number, and an empty object.
///
/// Expected behavior:
/// - each passes, and so does each leaf of a later build;
/// - each fault is refused.
#[test]
fn each_leaf_description_passes_the_leaf_schema() {
    let leaves: Vec<Value> = [whoami(), serve()]
        .into_iter()
        .map(|leaf| serde_json::to_value(LeafDescription::new(leaf).unwrap()).unwrap())
        .collect();
    let program = Described::Program {
        program: Program::of("1.2.3", "Apache-2.0"),
    };

    for leaf in &leaves {
        assert_eq!(complaints_at(SCHEMA, leaf), Ok(Vec::new()), "{leaf}");
        let described = json!({"leaf": leaf});
        assert_eq!(
            complaints_of_at(SCHEMA, "Described", &described),
            Ok(Vec::new())
        );
    }
    let program = serde_json::to_value(program).unwrap();
    assert_eq!(
        complaints_of_at(SCHEMA, "Described", &program),
        Ok(Vec::new())
    );
    let examples = json!(["a", "b", "c", "d"]);
    let stays_with_a_result = with(&leaves[1], "", "result", Some(json!("whoami.v1.json")));
    let events = Some(json!(["ready", "end"]));
    let finishes_with_events = with(&leaves[0], "", "events", events);
    let stays_with_a_time = with(&stays_with_a_result, "", "timeout_seconds", Some(json!(60)));
    for later in [&stays_with_a_time, &finishes_with_events] {
        assert_eq!(complaints_at(SCHEMA, later), Ok(Vec::new()), "{later}");
    }
    for planted in [
        with(&leaves[0], "", "examples", Some(examples)),
        with(&leaves[1], "", "path", Some(json!("Serve"))),
        with(&leaves[0], "", "effect", Some(json!("archive"))),
        with(&finishes_with_events, "", "result", None),
        with(&leaves[1], "", "permissions", Some(json!(["read"]))),
        with(&leaves[1], "", "events", None),
        with(&leaves[1], "", "events", Some(json!(["heartbeat"]))),
        with(&leaves[0], "", "result", None),
        with(&leaves[0], "", "timeout_seconds", None),
    ] {
        assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
    let senses = json!([{"word": {"word": "check", "page": "cli.md", "meaning": "what is found"}}]);
    let with_senses = json!({"leaf": leaves[0], "senses": senses});
    let senses_alone = json!({"senses": senses});
    for answer in [&with_senses, &senses_alone] {
        let complaints = complaints_of_at(SCHEMA, "Described", answer);
        assert_eq!(complaints, Ok(Vec::new()), "{answer}");
    }
    for planted in [
        with(&program, "", "leaf", Some(leaves[0].clone())),
        with(
            &with_senses,
            "",
            "program",
            Some(program["program"].clone()),
        ),
        with(&with_senses, "/leaf", "effect", Some(json!("archive"))),
        json!({"program": 1}),
        json!({}),
    ] {
        let complaints = complaints_of_at(SCHEMA, "Described", &planted);
        assert_ne!(complaints, Ok(Vec::new()), "{planted}");
    }
}

/// Returns the complaints of the schema that `name` names, a file among the published schemas and after it, where it has one, `#/$defs/<Name>`, about `value`.
fn complaints_of_named(name: &str, value: &Value) -> Result<Vec<String>, String> {
    let (file, definition) = name
        .split_once("#/$defs/")
        .map_or((name, None), |(file, definition)| (file, Some(definition)));
    let path = format!("contracts/schemas/{file}");
    if !generated().iter().any(|written| written.path == path) {
        return Err(format!("the crate writes no {path}"));
    }
    schema_at(&path)?;
    definition.map_or_else(
        || complaints_at(&path, value),
        |definition| complaints_of_at(&path, definition, value),
    )
}

/// Returns the name of `T`'s schema, and `value` as JSON.
fn named<T: LeafResult>(value: &T) -> (&'static str, Value) {
    (T::SCHEMA, serde_json::to_value(value).unwrap())
}

/// Each leaf's result names a schema that is published, and its value passes it.
///
/// Scenario: the schemas that `whoami`'s reply, `describe`'s result, `doctor`'s checks of which none failed, the program's version, the listing, `migrate`'s result, the reply of `start` that `runs start` gives, and what `runs read` gives name are looked up among the files that the crate generates, and a value of each is validated against its own: the listing of first words, `migrate`'s result with the version that it found and without, `start`'s reply with each verdict, and of `runs read` the reply of a whole record and of an update in which nothing changed, each whole, then a record cut to what fits a line, of a run that has ended and of an update that holds no run.
///
/// Expected behavior:
/// - each name is a file that the crate writes under `contracts/schemas/`, with a definition in it where the name gives one;
/// - each value passes its schema;
/// - a cut record with no `counts`, or with a count that is a text, does not pass what `runs read` names;
/// - `whoami`'s reply does not pass the schema that `doctor`'s checks name, so the names are not judged by a schema that takes anything.
#[test]
fn each_leaf_result_names_a_published_schema() {
    let reply = Whoami::Development {
        deployed: BTreeSet::from(["team-a".parse().unwrap()]),
    };
    let results = [
        named(&reply),
        named(&Described::Program {
            program: Program::of("1.2.3", "Apache-2.0"),
        }),
        named(&none_failed()),
        named(&Version {
            version: "0.1.0".to_owned(),
        }),
        named(&Listing::Groups(vec![Group {
            first_words: vec![FirstWord {
                word: "serve".to_owned(),
                description: "Start a server.".to_owned(),
            }],
        }])),
        named(&Migrated {
            left: 1,
            found: Some(0),
        }),
        named(&Migrated {
            left: 1,
            found: None,
        }),
    ]
    .into_iter()
    .chain(crate::client_values::start_replies().iter().map(named))
    .chain(
        (crate::client_values::read_replies().into_iter())
            .map(|reply| named(&ReadResult::Whole(Box::new(reply)))),
    )
    .chain(cut_records().iter().map(named))
    .collect::<Vec<_>>();

    for (name, value) in &results {
        assert_eq!(complaints_of_named(name, value), Ok(Vec::new()), "{name}");
    }
    let reply = serde_json::to_value(&reply).unwrap();
    assert_ne!(
        complaints_of_named(NoneFailed::SCHEMA, &reply),
        Ok(Vec::new())
    );
    for unlike in [
        json!({"number": 3}),
        json!({"number": 3, "counts": {"firings": "2"}}),
    ] {
        assert_ne!(
            complaints_of_named(ReadResult::SCHEMA, &unlike),
            Ok(Vec::new()),
            "{unlike}"
        );
    }
}

/// Returns what `runs read` gives of two records cut to what fits a line: of a run that has ended, and of an update that holds no run.
fn cut_records() -> [ReadResult; 2] {
    let counts = BTreeMap::from([("firings".to_owned(), 2), ("tokens".to_owned(), 0)]);
    let ended = CutRun {
        run: serde_json::from_value(json!("0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d")).unwrap(),
        workflow: serde_json::from_value(json!("refunds")).unwrap(),
        revision: format!("sha256:{}", "0".repeat(64)).parse().unwrap(),
        status: "completed".to_owned(),
        started_at: "2026-12-25T09:00:00Z".parse().unwrap(),
        ended_at: Some("2026-12-25T09:01:00Z".parse().unwrap()),
    };
    [
        ReadResult::Cut(CutRecord {
            number: NonZeroU64::new(7).unwrap(),
            run: Some(ended),
            counts: counts.clone(),
        }),
        ReadResult::Cut(CutRecord {
            number: NonZeroU64::new(8).unwrap(),
            run: None,
            counts,
        }),
    ]
}
