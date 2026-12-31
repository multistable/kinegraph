// SPDX-License-Identifier: Apache-2.0
//! The program's own reasons against the command line's table, the project page's and the converting page's, and beside the API's.

use kinegraph_output::{
    Answers, CredentialSource, ListenWhy, NotConvertedWhy, NotGivenWhy, ProgramReason, Reason,
};

use crate::tables::{quoted, table};

/// The page that states the program's reasons, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// The page that states the reasons of the leaves that work on a project, as the repository holds it.
const PROJECT: &str = include_str!("../../../../../../docs/spec/project.md");

/// The page that states the reason of `convert`, as the repository holds it.
const CONVERTING: &str = include_str!("../../../../../../docs/spec/converting.md");

/// Returns the texts that a reason's cell of keys quotes as values, or as other words, and not as keys, each beside its reason, as the types name them: where `credential_unusable`'s `source` is, the cases of the `why` of `listen_refused`, of `manifests_not_given` and of `not_converted`, the leaf `dev` and the field `details`, which `manifests_not_given`'s cell names, and the option `--document` and the field `agent_spec_version`, which `not_converted`'s does. A text that the page quotes and that is neither a key nor named here fails the comparison until it is named.
fn values() -> Vec<(&'static str, &'static str)> {
    let sources = CredentialSource::ALL.map(|source| ("credential_unusable", source.name()));
    let whys = ListenWhy::ALL.map(|why| ("listen_refused", why.name()));
    let not_given = NotGivenWhy::WHYS.map(|why| ("manifests_not_given", why));
    let not_converted = NotConvertedWhy::WHYS.map(|why| ("not_converted", why));
    let named = [
        ("manifests_not_given", "dev"),
        ("manifests_not_given", "details"),
        ("not_converted", "--document"),
        ("not_converted", "agent_spec_version"),
    ];
    [
        sources.as_slice(),
        whys.as_slice(),
        not_given.as_slice(),
        not_converted.as_slice(),
        named.as_slice(),
    ]
    .concat()
}

/// A reason as one side states it: its name, code, who answers it and the keys of its details.
type Stated = (String, String, String, Vec<String>);

/// Returns the words that the cell of keys of the reason `name` quotes as keys, each once, in their order.
fn quoted_keys(name: &str, cell: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for quoted in quoted(cell) {
        if !values().contains(&(name, quoted.as_str())) && !keys.contains(&quoted) {
            keys.push(quoted);
        }
    }
    keys
}

/// Returns the rows of the table of the program's reasons that `page` holds, each as the reason it states, or none where a row has another form.
fn tabled(page: &str) -> Option<Vec<Stated>> {
    let rows = table(page, "| Reason | Code | Answers | Given where |")?;
    rows.iter()
        .skip(1)
        .map(|cells| {
            let [_, name, code, answers, _, details, _] = cells.as_slice() else {
                return None;
            };
            let name = quoted(name).first()?.clone();
            let keys = quoted_keys(&name, details);
            Some((
                name,
                quoted(code).first()?.clone(),
                quoted(answers).first()?.clone(),
                keys,
            ))
        })
        .collect()
}

/// Returns the reasons as the type states them, in its order.
fn typed() -> Vec<Stated> {
    ProgramReason::ALL
        .into_iter()
        .map(|reason| {
            (
                reason.name().to_owned(),
                reason.code().name().to_owned(),
                reason.answers().name().to_owned(),
                reason.details().iter().map(|&key| key.to_owned()).collect(),
            )
        })
        .collect()
}

/// Returns the rows of the three tables of the program's reasons, the command line's, then the project page's and then the converting page's, each as the reason it states, or none where a row has another form.
fn every(cli: &str, project: &str, converting: &str) -> Option<Vec<Stated>> {
    Some([tabled(cli)?, tabled(project)?, tabled(converting)?].concat())
}

/// The program's reasons are those of the command line's table, then of the project page's and then of the converting page's, in their order, each with its code, who answers it and the keys of its details.
///
/// Scenario: the table of the program's own reasons of `docs/spec/cli.md` §5, that of the reasons of `docs/spec/project.md` §7 and that of the reason of `docs/spec/converting.md` §5 are read, and compared with every reason that the type lists.
///
/// Expected behavior:
/// - there are twenty-six in the first, five in the second and one in the third;
/// - each has the name, the code, who answers it and the keys of details that its row gives, in the row's order.
#[test]
fn the_programs_reasons_are_section_5s_table() {
    let counts = [CLI, PROJECT, CONVERTING].map(|page| tabled(page).unwrap().len());

    assert_eq!(counts, [26, 5, 1]);
    assert_eq!(Some(typed()), every(CLI, PROJECT, CONVERTING));
}

/// A row that the type does not state is found: another code, a key more, `server` for a reason that answers `caller` and the reverse, and a reason more, named as one of the API's; of the project page's table, another code and a key more; and of the converting page's, another code and a key more.
///
/// Scenario: each page's table is planted with one change at a time, and the two are compared with the type.
///
/// Expected behavior:
/// - each planted table differs from the type.
#[test]
fn a_planted_table_of_the_programs_reasons_differs() {
    let plants = [
        (
            "| `no_file` | `not_found` |",
            "| `no_file` | `invalid_input` |",
        ),
        (
            "| `status`, where the reply's status was read |",
            "| `status` and `body`, where the reply's status was read |",
        ),
        (
            "| `store_refused` | `refused` | `caller` |",
            "| `store_refused` | `refused` | `server` |",
        ),
        (
            "| `reply_unread` | `generic` | `server` |",
            "| `reply_unread` | `generic` | `caller` |",
        ),
        (
            "| `write_refused` |",
            "| `not_found` | `not_found` | `caller` | it is not there | |\n| `write_refused` |",
        ),
    ];

    for (row, with) in plants {
        let planted = CLI.replacen(row, with, 1);
        assert_ne!(planted, CLI, "{row} is no longer on the page");
        assert_ne!(
            every(&planted, PROJECT, CONVERTING),
            Some(typed()),
            "{with}"
        );
    }
    let plants = [
        (
            "| `lock_stale` | `generic` |",
            "| `lock_stale` | `invalid_input` |",
        ),
        (
            "and then `kind`, that kind with its version;",
            "and then `kind` and `digest`, that kind with its version;",
        ),
    ];
    for (row, with) in plants {
        let planted = PROJECT.replacen(row, with, 1);
        assert_ne!(planted, PROJECT, "{row} is no longer on the page");
        assert_ne!(every(CLI, &planted, CONVERTING), Some(typed()), "{with}");
    }
    let plants = [
        (
            "| `not_converted` | `invalid_input` |",
            "| `not_converted` | `refused` |",
        ),
        (
            "with `trigger`, the trigger's id |",
            "with `trigger` and `node`, the trigger's id |",
        ),
    ];
    for (row, with) in plants {
        let planted = CONVERTING.replacen(row, with, 1);
        assert_ne!(planted, CONVERTING, "{row} is no longer on the page");
        assert_ne!(every(CLI, PROJECT, &planted), Some(typed()), "{with}");
    }
}

/// No name is both a reason of the program's and one of the API's, so a reason's name says whose it is.
///
/// Scenario: every name of the two lists is looked up in the other.
///
/// Expected behavior:
/// - no program's reason has the name of one of the API's;
/// - no API's reason has the name of one of the program's.
#[test]
fn no_name_is_both_the_programs_and_the_apis() {
    for reason in ProgramReason::ALL {
        assert_eq!(Reason::named(reason.name()), None, "{}", reason.name());
    }
    for reason in Reason::ALL {
        assert_eq!(
            ProgramReason::named(reason.name()),
            None,
            "{}",
            reason.name()
        );
    }
}

/// Four reasons answer `server`, two of the API's and two of the program's, and every other answers `caller`.
///
/// Scenario: every reason of the two lists is asked who answers it.
///
/// Expected behavior:
/// - `forbidden`, `internal_error`, `server_unverified` and `reply_unread` answer `server`, and no other does.
#[test]
fn only_four_reasons_answer_server() {
    let api = Reason::ALL
        .into_iter()
        .filter(|reason| reason.answers() == Answers::Server)
        .map(Reason::name);
    let program = ProgramReason::ALL
        .into_iter()
        .filter(|reason| reason.answers() == Answers::Server)
        .map(ProgramReason::name);

    assert_eq!(
        api.chain(program).collect::<Vec<_>>(),
        [
            "forbidden",
            "internal_error",
            "server_unverified",
            "reply_unread"
        ]
    );
}

/// A reason of the program's is found by its name, and by nothing else.
///
/// Scenario: each reason's name is looked up, and so are a name of the API's, a name of no reason and a name in another case.
///
/// Expected behavior:
/// - each name gives its reason;
/// - `forbidden`, `gone` and `No_file` give none.
#[test]
fn a_programs_reason_is_found_by_its_name_alone() {
    for reason in ProgramReason::ALL {
        assert_eq!(ProgramReason::named(reason.name()), Some(reason));
    }
    for name in ["forbidden", "gone", "No_file"] {
        assert_eq!(ProgramReason::named(name), None, "{name}");
    }
}

/// Each of the program's reasons has a message and a fix of its own, each one sentence, and no fix repeats its message.
///
/// Scenario: the message and the fix of every reason are read.
///
/// Expected behavior:
/// - each opens with a capital and ends with a full stop, and holds no line feed and no full stop followed by a space;
/// - no two reasons share a message, nor a fix;
/// - no fix is its reason's message.
#[test]
fn every_programs_reason_has_two_sentences_of_its_own() {
    let mut messages = Vec::new();
    let mut fixes = Vec::new();
    for reason in ProgramReason::ALL {
        for sentence in [reason.message(), reason.fix()] {
            assert!(
                sentence.starts_with(|first: char| first.is_ascii_uppercase())
                    && sentence.ends_with('.')
                    && !sentence.contains('\n')
                    && !sentence.contains(". "),
                "{}: {sentence}",
                reason.name()
            );
        }
        assert_ne!(reason.message(), reason.fix(), "{}", reason.name());
        assert!(!messages.contains(&reason.message()), "{}", reason.name());
        assert!(!fixes.contains(&reason.fix()), "{}", reason.name());
        messages.push(reason.message());
        fixes.push(reason.fix());
    }
}
