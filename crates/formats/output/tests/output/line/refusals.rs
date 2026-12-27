// SPDX-License-Identifier: Apache-2.0
//! The program's own refusals: each writes its reason's keys alone, and the words of `why` that this build writes are the page's.

use std::num::NonZeroU32;

use graphs::{Finding, Rule};
use kinegraph_output::{
    Code, CredentialSource, CredentialUnusable, CredentialWhy, DocumentRefused, FileRefused,
    FileUnreadable, InvalidArgument, InvalidVariable, InvalidWord, Layer, LeafTimedOut,
    ListenRefused, ListenWhy, NoFile, NotPassed, ProgramReason, ProgramRefusal, ReplyUnread,
    RunnerRefused, ScenarioRefused, ServerUnreachable, ServerUnverified, SettingRefusal,
    SettingsRefused, StoreRefused, StoreUnreachable, UnchangedRetry, Unconfirmed, UnknownLeaf,
    UnknownOption, UnreachableWhy,
};
use serde_json::{Value, json};

use crate::doctor::checks::not_ready;
use crate::line::readers::refusal;
use crate::schemas::{complaints_at, planted_findings, with};
use crate::tables::quoted;

/// The page that states the program's reasons, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// The keys that a reason's row gives and that this build does not write: `sqlstate`, which only a `postgres` database gives.
const NOT_WRITTEN: [(&str, &str); 1] = [("store_unreachable", "sqlstate")];

/// Returns one, as a line or a column counts from it.
fn one() -> NonZeroU32 {
    NonZeroU32::MIN
}

/// Returns a refusal of every case, each with every key that it can write.
pub(crate) fn every_refusal() -> Vec<ProgramRefusal> {
    std::iter::successors(after(None), |refusal| after(Some(refusal))).collect()
}

/// Returns the refusal that the test lists after `refusal`, or the first where it is none: a match that names every case, so that a case added to the type does not build until it has an arm here. The walk lists a case only where another case's arm leads to it, so whoever adds a case leads the walk to it.
fn after(refusal: Option<&ProgramRefusal>) -> Option<ProgramRefusal> {
    let path = "/srv/flows/refunds.yaml".to_owned();
    let listed = || Some(vec!["--status".to_owned()]);
    let next = match refusal {
        None => ProgramRefusal::InvalidWord(InvalidWord { index: one() }),
        Some(ProgramRefusal::InvalidWord(_)) => ProgramRefusal::UnknownLeaf(UnknownLeaf {
            words: "chek".to_owned(),
        }),
        Some(ProgramRefusal::UnknownLeaf(_)) => ProgramRefusal::UnknownOption(UnknownOption {
            option: "--stats".to_owned(),
            closest: listed(),
        }),
        Some(ProgramRefusal::UnknownOption(_)) => {
            ProgramRefusal::InvalidVariable(InvalidVariable {
                variable: "KINEGRAPH_OUTPUT".to_owned(),
                expected: "`json` or `human`".to_owned(),
            })
        }
        Some(ProgramRefusal::InvalidVariable(_)) => {
            ProgramRefusal::InvalidArgument(InvalidArgument {
                argument: "status".to_owned(),
                expected: "one of the statuses of a run".to_owned(),
                valid: listed(),
            })
        }
        Some(ProgramRefusal::InvalidArgument(_)) => ProgramRefusal::Unconfirmed(Unconfirmed {
            would: "Delete the record of the run.".to_owned(),
        }),
        Some(ProgramRefusal::Unconfirmed(_)) => ProgramRefusal::NoSpace,
        Some(ProgramRefusal::NoSpace) => ProgramRefusal::CredentialUnusable(CredentialUnusable {
            source: CredentialSource::File,
            why: CredentialWhy::TooLong,
        }),
        Some(ProgramRefusal::CredentialUnusable(_)) => ProgramRefusal::NoFile(NoFile { path }),
        Some(ProgramRefusal::NoFile(_)) => ProgramRefusal::ReadRefused(FileRefused {
            path,
            why: "Permission denied".to_owned(),
        }),
        Some(ProgramRefusal::ReadRefused(_)) => {
            ProgramRefusal::FileUnreadable(FileUnreadable::NotToml {
                path,
                line: one(),
                column: one(),
            })
        }
        Some(ProgramRefusal::FileUnreadable(_)) => {
            ProgramRefusal::SettingsRefused(SettingsRefused {
                count: 1,
                settings: vec![SettingRefusal::new(
                    "mode",
                    Layer::Option,
                    "Give `--mode` `development` or `production`.".to_owned(),
                )],
            })
        }
        Some(ProgramRefusal::SettingsRefused(_)) => {
            ProgramRefusal::StoreRefused(StoreRefused::InUse)
        }
        Some(
            later @ (ProgramRefusal::StoreRefused(_)
            | ProgramRefusal::StoreUnreachable(_)
            | ProgramRefusal::ListenRefused(_)
            | ProgramRefusal::RunnerRefused(_)
            | ProgramRefusal::ServerUnreachable(_)
            | ProgramRefusal::ServerUnverified(_)
            | ProgramRefusal::LeafTimedOut(_)
            | ProgramRefusal::NotReady(_)
            | ProgramRefusal::UnchangedRetry(_)
            | ProgramRefusal::ReplyUnread(_)
            | ProgramRefusal::DocumentRefused(_)
            | ProgramRefusal::ScenarioRefused(_)
            | ProgramRefusal::NotPassed(_)
            | ProgramRefusal::WriteRefused(_)
            | ProgramRefusal::PathTaken(_)
            | ProgramRefusal::ProjectRefused(_)
            | ProgramRefusal::ManifestsNotGiven(_)
            | ProgramRefusal::LockStale(_)
            | ProgramRefusal::NoKind(_)),
        ) => return after_a_store(later),
    };
    Some(next)
}

/// Returns the refusal that the test lists after `refusal`, from a store's on, as [`after`] does; the earlier cases are [`after`]'s, and lead to none here.
fn after_a_store(refusal: &ProgramRefusal) -> Option<ProgramRefusal> {
    let path = "/srv/flows/refunds.yaml".to_owned();
    let server = "https://kinegraph.example".to_owned();
    let next = match refusal {
        ProgramRefusal::InvalidWord(_)
        | ProgramRefusal::UnknownLeaf(_)
        | ProgramRefusal::UnknownOption(_)
        | ProgramRefusal::InvalidVariable(_)
        | ProgramRefusal::InvalidArgument(_)
        | ProgramRefusal::Unconfirmed(_)
        | ProgramRefusal::NoSpace
        | ProgramRefusal::CredentialUnusable(_)
        | ProgramRefusal::NoFile(_)
        | ProgramRefusal::ReadRefused(_)
        | ProgramRefusal::FileUnreadable(_)
        | ProgramRefusal::SettingsRefused(_) => return None,
        ProgramRefusal::WriteRefused(_)
        | ProgramRefusal::PathTaken(_)
        | ProgramRefusal::ProjectRefused(_)
        | ProgramRefusal::ManifestsNotGiven(_)
        | ProgramRefusal::LockStale(_)
        | ProgramRefusal::NoKind(_) => return crate::line::project::after_a_write(refusal),
        ProgramRefusal::StoreRefused(_) => ProgramRefusal::StoreUnreachable(StoreUnreachable {
            why: "disk I/O error".to_owned(),
        }),
        ProgramRefusal::StoreUnreachable(_) => ProgramRefusal::ListenRefused(ListenRefused {
            listen: "127.0.0.1:5463".to_owned(),
            why: ListenWhy::InUse,
        }),
        ProgramRefusal::ListenRefused(_) => ProgramRefusal::RunnerRefused(RunnerRefused {
            said: "the server's worker of Temporal's was not made".to_owned(),
        }),
        ProgramRefusal::RunnerRefused(_) => ProgramRefusal::ServerUnreachable(ServerUnreachable {
            server: server.clone(),
            why: UnreachableWhy::NoReply,
        }),
        ProgramRefusal::ServerUnreachable(_) => {
            ProgramRefusal::ServerUnverified(ServerUnverified { server })
        }
        ProgramRefusal::ServerUnverified(_) => ProgramRefusal::LeafTimedOut(LeafTimedOut {
            timeout_seconds: 30,
        }),
        ProgramRefusal::LeafTimedOut(_) => ProgramRefusal::NotReady(not_ready()),
        ProgramRefusal::NotReady(_) => ProgramRefusal::UnchangedRetry(
            UnchangedRetry::of(ProgramReason::InvalidArgument).unwrap(),
        ),
        ProgramRefusal::UnchangedRetry(_) => {
            ProgramRefusal::ReplyUnread(ReplyUnread { status: Some(200) })
        }
        ProgramRefusal::ReplyUnread(_) => ProgramRefusal::DocumentRefused(DocumentRefused {
            count: 0,
            findings: Vec::new(),
        }),
        ProgramRefusal::DocumentRefused(_) => ProgramRefusal::ScenarioRefused(ScenarioRefused {
            count: 0,
            scenarios: Vec::new(),
        }),
        ProgramRefusal::ScenarioRefused(_) => ProgramRefusal::NotPassed(NotPassed {
            passed: 1,
            not_passed: 0,
            scenarios: Vec::new(),
        }),
        ProgramRefusal::NotPassed(_) => ProgramRefusal::WriteRefused(FileRefused {
            path,
            why: "Read-only file system".to_owned(),
        }),
    };
    Some(next)
}

/// Each refusal writes its reason's keys alone, and the cases of a reason, together, with every key that each can write, each key that its reason's row gives; every reason has a case.
///
/// Scenario: a refusal of every case, each with every key that it can write, has its details written, and the keys that the cases of each reason write together are compared with the keys that the reason states; `manifests_not_given` is listed twice, since its `status` and its `kind` stand beside two cases of its `why`.
///
/// Expected behavior:
/// - no refusal writes a key that its reason does not state, but `store_refused`, whose keys beside `why` the stores' test holds;
/// - the cases of each reason write together every key that it states, in any order (command line §13), but `sqlstate`, which only a `postgres` database gives;
/// - the reasons of the cases, each once where it is listed twice in a row, are every reason, in the type's order.
#[test]
fn each_program_refusal_writes_its_reasons_keys_alone() {
    let refusals = every_refusal();
    let mut reasons: Vec<ProgramReason> = refusals.iter().map(ProgramRefusal::reason).collect();
    reasons.dedup();

    for &reason in &reasons {
        let mut written: Vec<String> = Vec::new();
        for refusal in refusals.iter().filter(|refusal| refusal.reason() == reason) {
            let keys: Vec<String> = refusal.details().keys().cloned().collect();
            if reason == ProgramReason::StoreRefused {
                assert_eq!(keys.first().map(String::as_str), Some("why"));
            }
            written.extend(keys);
        }
        let mut stated: Vec<String> = (reason.details().iter())
            .filter(|key| !NOT_WRITTEN.contains(&(reason.name(), key)))
            .map(|&key| key.to_owned())
            .collect();
        written.sort();
        written.dedup();
        stated.sort();
        if reason != ProgramReason::StoreRefused {
            assert_eq!(written, stated, "{}", reason.name());
        }
    }
    assert_eq!(reasons, ProgramReason::ALL);
}

/// Refusals write their details as the line's `error` holds them.
///
/// Scenario: five refusals are written: one of a credential, a settings file that is not TOML, a folder given as a file, a repeat, and `no_space`.
///
/// Expected behavior:
/// - each writes exactly the object below.
#[test]
fn a_refusal_writes_its_details_as_the_line_holds_them() {
    let refusals = [
        ProgramRefusal::CredentialUnusable(CredentialUnusable {
            source: CredentialSource::Variable,
            why: CredentialWhy::WhiteSpace,
        }),
        ProgramRefusal::FileUnreadable(FileUnreadable::NotToml {
            path: "/srv/kinegraph.toml".to_owned(),
            line: NonZeroU32::new(3).unwrap(),
            column: NonZeroU32::new(7).unwrap(),
        }),
        ProgramRefusal::FileUnreadable(FileUnreadable::Folder {
            path: "/srv".to_owned(),
        }),
        ProgramRefusal::UnchangedRetry(UnchangedRetry::of(ProgramReason::NoSpace).unwrap()),
        ProgramRefusal::NoSpace,
    ];

    let written: Vec<Value> = refusals
        .iter()
        .map(|refusal| Value::Object(refusal.details()))
        .collect();

    assert_eq!(
        written,
        [
            json!({"source": "variable", "why": "white_space"}),
            json!({"why": "not_toml", "path": "/srv/kinegraph.toml", "line": 3, "column": 7}),
            json!({"why": "folder", "path": "/srv"}),
            json!({"reason": "no_space", "fix": ProgramReason::NoSpace.fix()}),
            json!({}),
        ]
    );
}

/// An unchanged retry is made of a reason of `usage` alone, since no other refusal is given as one (command line §12).
///
/// Scenario: an unchanged retry is asked of every reason of the program's.
///
/// Expected behavior:
/// - it is made of each reason whose code is `usage`, and of no other.
#[test]
fn an_unchanged_retry_is_of_a_usage_reason_alone() {
    for reason in ProgramReason::ALL {
        assert_eq!(
            UnchangedRetry::of(reason).is_some(),
            reason.code() == Code::Usage,
            "{}",
            reason.name()
        );
    }
}

/// Returns the words that the sentence of §5 opening with `opening` quotes after the words that the opening quotes, to the end of the sentence or of the table's cell, or none where the page has no such sentence.
fn sentence(page: &str, opening: &str) -> Option<Vec<String>> {
    let start = page.find(opening)?;
    let rest = page.get(start..)?;
    let end = ([". ", " |"].iter().filter_map(|stop| rest.find(stop)).min()).unwrap_or(rest.len());
    let words = quoted(rest.get(..end)?);
    Some(words.into_iter().skip(quoted(opening).len()).collect())
}

/// Returns the words of `why` that this build writes, as the types state them: the opening of its sentence, and the names of its cases in order.
fn typed_whys() -> [(&'static str, Vec<String>); 4] {
    let named = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    [
        (
            "`credential_unusable`'s is",
            named(&CredentialWhy::ALL.map(CredentialWhy::name)),
        ),
        ("`file_unreadable`'s is", named(&FileUnreadable::WHYS)),
        (
            "`listen`, as the settings give it, and `why`, which is",
            named(&ListenWhy::ALL.map(ListenWhy::name)),
        ),
        (
            "`server_unreachable`'s is",
            named(&UnreachableWhy::ALL.map(UnreachableWhy::name)),
        ),
    ]
}

/// The words of `why` that this build writes are those that their sentence of §5 names, in its order, and a case that the type writes is the one that it names.
///
/// Scenario: the sentences of `docs/spec/cli.md` §5 that name the cases of `why` of `credential_unusable`, `file_unreadable` and `server_unreachable`, and the cell of `listen_refused`'s row that names its own, are read, compared with the types, and planted with a case more; then a case of each type is written, and every case of `ListenWhy`, `CredentialSource`, `CredentialWhy` and `UnreachableWhy` alone.
///
/// Expected behavior:
/// - each sentence quotes the type's cases, in order, and nothing else;
/// - each planted sentence differs;
/// - a case writes its name as `why`, and each case of a file that is not read writes the name that the type lists for it;
/// - every case of the four types writes its `name()`, so the words that the page is held to are those that the program writes.
#[test]
fn the_words_of_why_that_this_build_writes_are_section_5s() {
    for (opening, names) in typed_whys() {
        assert_eq!(sentence(CLI, opening), Some(names.clone()), "{opening}");
        let planted = CLI.replacen(opening, &format!("{opening} `gone`, or"), 1);
        assert_ne!(sentence(&planted, opening), Some(names), "{opening}");
    }
    let written = serde_json::to_value(ServerUnreachable {
        server: "http://127.0.0.1:5463".to_owned(),
        why: UnreachableWhy::InFront,
    })
    .unwrap();
    assert_eq!(written["why"], UnreachableWhy::InFront.name());
    let written = serde_json::to_value(CredentialUnusable {
        source: CredentialSource::File,
        why: CredentialWhy::ControlCharacter,
    })
    .unwrap();
    assert_eq!(written["why"], CredentialWhy::ControlCharacter.name());
    let named = |written: Value, name: &str| assert_eq!(written, json!(name), "{name}");
    for why in ListenWhy::ALL {
        named(serde_json::to_value(why).unwrap(), why.name());
    }
    for source in CredentialSource::ALL {
        named(serde_json::to_value(source).unwrap(), source.name());
    }
    for why in CredentialWhy::ALL {
        named(serde_json::to_value(why).unwrap(), why.name());
    }
    for why in UnreachableWhy::ALL {
        named(serde_json::to_value(why).unwrap(), why.name());
    }
    let path = String::new;
    let unreadable = [
        FileUnreadable::Folder { path: path() },
        FileUnreadable::NotUtf8 { path: path() },
        FileUnreadable::NotToml {
            path: path(),
            line: one(),
            column: one(),
        },
    ];
    let whys = unreadable.map(|why| serde_json::to_value(why).unwrap()["why"].clone());
    assert_eq!(whys, FileUnreadable::WHYS.map(Value::from));
}

/// A `reply_unread` holds its `status` where the reply's status was read, and leaves it out where none was: the line's schema takes both, and refuses a `status` that is no number, `null` among them (command line §5).
///
/// Scenario: a `reply_unread` with no status and one with the status 502 are written as the program's line, and validated against `contracts/schemas/line.v1.json`; then the one with no status is given a `status` of `"x"`, and one of `null`.
///
/// Expected behavior:
/// - with no status its details are `{}`, with 502 they are `{"status": 502}`, and both lines pass;
/// - each planted `status` is refused.
#[test]
fn a_reply_unread_holds_its_status_where_one_was_read() {
    let schema = "contracts/schemas/line.v1.json";
    let [none, read] = [None, Some(502)]
        .map(|status| refusal(&ProgramRefusal::ReplyUnread(ReplyUnread { status })));

    assert_eq!(
        (&none["error"]["details"], &read["error"]["details"]),
        (&json!({}), &json!({"status": 502}))
    );
    for line in [&none, &read] {
        assert_eq!(complaints_at(schema, line), Ok(Vec::new()), "{line}");
    }
    for status in [json!("x"), Value::Null] {
        let planted = with(&none, "/error/details", "status", Some(status));
        assert_ne!(complaints_at(schema, &planted), Ok(Vec::new()), "{planted}");
    }
}

/// A finding that the line of `document_refused` holds keeps its form: its place in a file whole or not at all, its line and its column each from 1 to 4,294,967,295, and its rule written as a rule's name.
///
/// Scenario: the line of a document refused for one finding is given, in that finding, a place in a file at line and column 1, and at line and column 4,294,967,295; then it is planted with one fault at a time in that finding, each one member away from a value that passes, and validated against `contracts/schemas/line.v1.json`: `file` alone; the place at the most with no `column`, and at line 4,294,967,296; the place at the least at column 0; no `rule`; and `rule` as `"Not-A-Name"`.
///
/// Expected behavior:
/// - the line as it is written has no complaint, and none with its place at the least or at the most;
/// - each planted line has a complaint.
#[test]
fn a_finding_that_a_line_holds_keeps_its_form() {
    let schema = "contracts/schemas/line.v1.json";
    let finding = Finding {
        at: "/nodes/0/kind".parse().unwrap(),
        location: None,
        rule: Rule::NoManifest,
        message: "The kind `shop.refnud@1` is not in the lock file.".to_owned(),
    };
    let line = refusal(&ProgramRefusal::DocumentRefused(DocumentRefused {
        count: 1,
        findings: vec![finding],
    }));
    let (placed, planted) = planted_findings(&line, "/error/details/findings/0");

    assert_eq!(complaints_at(schema, &line), Ok(Vec::new()));
    for line in placed {
        assert_eq!(complaints_at(schema, &line), Ok(Vec::new()), "{line}");
    }
    for line in planted {
        assert_ne!(complaints_at(schema, &line), Ok(Vec::new()), "{line}");
    }
}
