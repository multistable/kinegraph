// SPDX-License-Identifier: Apache-2.0
//! What a leaf that asks a server is told: the variables of command line §6, judged before `--help` in the order of §6's table, and the server, the space and the credential, judged in the order of §5.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use exchange::DEVELOPMENT;
use kinegraph_cli_client::{Client, Options, Untold, Variables};
use output::{
    CredentialSource, CredentialUnusable, CredentialWhy, InvalidArgument, InvalidVariable, Named,
    ProgramRefusal, ServerAsked, Source, SpaceAsked,
};

use crate::aids::{client, told};

/// Returns the variable that a refusal of one names, or none where it is no `invalid_variable`.
fn invalid(refusal: ProgramRefusal) -> Option<String> {
    if let ProgramRefusal::InvalidVariable(InvalidVariable { variable, .. }) = refusal {
        Some(variable)
    } else {
        None
    }
}

/// Returns why a leaf told `options` and `variables` is not told a client.
fn untold(options: Options, variables: &HashMap<OsString, OsString>) -> Untold {
    let judged = Variables::judged(variables, |_| false).unwrap();
    *Client::told(judged, options, variables).unwrap_err()
}

/// The variables are judged in the order of their table, and none is read whose option the words give.
///
/// Scenario: `KINEGRAPH_SERVER` writes no address, `KINEGRAPH_SPACE` is not UTF-8, and both of the credential's variables are given; they are judged with no option given, then with `--server` given, then with `--server` and `--space` given.
///
/// Expected behavior:
/// - with no option, `KINEGRAPH_SERVER` is refused as `invalid_variable`, as the first of the table;
/// - with `--server`, `KINEGRAPH_SPACE` is, its server's variable not read;
/// - with both, `KINEGRAPH_CREDENTIAL_FILE` is, since the credential has no option.
#[test]
fn the_variables_are_judged_in_their_order_and_none_whose_option_is_given() {
    let mut variables = told(&[
        ("KINEGRAPH_SERVER", "a-host"),
        ("KINEGRAPH_CREDENTIAL", "s3cr3t"),
        ("KINEGRAPH_CREDENTIAL_FILE", "credential"),
    ]);
    variables.insert("KINEGRAPH_SPACE".into(), OsString::from_vec(vec![0xff]));

    let refused = |given: &[&str]| {
        invalid(Variables::judged(&variables, |member| given.contains(&member)).unwrap_err())
    };

    assert_eq!(
        [
            refused(&[]),
            refused(&["server"]),
            refused(&["server", "space"])
        ],
        [
            Some("KINEGRAPH_SERVER".to_owned()),
            Some("KINEGRAPH_SPACE".to_owned()),
            Some("KINEGRAPH_CREDENTIAL_FILE".to_owned())
        ]
    );
}

/// A leaf asks the server of its option, else of its variable, else the development server, and its line names it as the address was parsed.
///
/// Scenario: a leaf in the space `shop` is told `--server HTTP://Example.ORG:8080/` and the variable `http://127.0.0.1:9000`; then the variable alone; then neither.
///
/// Expected behavior:
/// - the first asks the option's server, written `http://example.org:8080`, from `option`;
/// - the second the variable's, from `variable`;
/// - the third the development server, from `default`;
/// - each names the space `shop`, from its option.
#[test]
fn a_server_is_the_options_then_the_variables_then_the_development_one() {
    let variables = told(&[("KINEGRAPH_SERVER", "http://127.0.0.1:9000")]);
    let place = |server: Option<&str>, variables: &HashMap<OsString, OsString>| {
        let mut options = Options::default();
        if let Some(server) = server {
            options.take("server", server).unwrap().unwrap();
        }
        options.take("space", "shop").unwrap().unwrap();
        let judged = Variables::judged(variables, |member| {
            member == "space" || (member == "server" && server.is_some())
        });
        let told = Client::told(judged.unwrap(), options, variables).unwrap();
        told.place().clone()
    };

    let asked = [
        place(Some("HTTP://Example.ORG:8080/"), &variables),
        place(None, &variables),
        place(None, &told(&[])),
    ];

    let server = |value: &str, source| ServerAsked {
        value: value.to_owned(),
        source,
    };
    assert_eq!(
        asked.clone().map(|place| place.server),
        [
            Some(server("http://example.org:8080", Source::Option)),
            Some(server("http://127.0.0.1:9000", Source::Variable)),
            Some(server(DEVELOPMENT, Source::Default)),
        ]
    );
    let shop = SpaceAsked {
        value: "shop".parse().unwrap(),
        source: Named::Option,
    };
    assert_eq!(
        asked.map(|place| place.space),
        [Some(shop.clone()), Some(shop.clone()), Some(shop)]
    );
}

/// A server is written again as it was parsed: its scheme and its host in small letters, an IPv6 host in its shortest form, and its port where one is written, with no `/` after it.
///
/// Scenario: a leaf is told `HTTPS://Example.ORG:0443/`, then `http://[0:0:0:0:0:0:0:1]`, then `http://[::FFFF:7F00:1]:80`.
///
/// Expected behavior:
/// - the first is written `https://example.org:443`, its port written though it is the scheme's own;
/// - the second `http://[::1]`, with no port;
/// - the third `http://[::ffff:127.0.0.1]:80`.
#[test]
fn a_server_is_written_again_as_it_was_parsed() {
    let written = [
        "HTTPS://Example.ORG:0443/",
        "http://[0:0:0:0:0:0:0:1]",
        "http://[::FFFF:7F00:1]:80",
    ]
    .map(|server| {
        client(server, "shop", &told(&[]))
            .place()
            .server
            .clone()
            .unwrap()
            .value
    });

    assert_eq!(
        written,
        [
            "https://example.org:443",
            "http://[::1]",
            "http://[::ffff:127.0.0.1]:80"
        ]
    );
}

/// A leaf told no space is refused as `no_space`, with the server that it was to ask in its line; a space's name not of principals §1's form is refused as it is told, by `--space` or by `KINEGRAPH_SPACE`.
///
/// Scenario: a leaf is told no space; then `--space` is given an empty value, `Shop's`, and a name of 64 characters; then `KINEGRAPH_SPACE` holds `Shop's`.
///
/// Expected behavior:
/// - the first is refused as `no_space`, its place naming the development server and no space;
/// - each `--space` is `invalid_argument` of `--space`, and the variable `invalid_variable` of `KINEGRAPH_SPACE`, each saying the space's form.
#[test]
fn a_leaf_told_no_space_or_one_not_of_its_form_is_refused() {
    let form = "a space's name: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most";
    let Untold { place, refusal } = untold(Options::default(), &told(&[]));
    let long = "s".repeat(64);
    let options = ["", "Shop's", long.as_str()].map(|space| {
        Options::default()
            .take("space", space)
            .unwrap()
            .unwrap_err()
    });
    let variable =
        Variables::judged(&told(&[("KINEGRAPH_SPACE", "Shop's")]), |_| false).unwrap_err();

    assert_eq!(refusal, ProgramRefusal::NoSpace);
    assert_eq!(
        place.server.map(|server| server.value),
        Some(DEVELOPMENT.to_owned())
    );
    assert_eq!(place.space, None);
    let argument = ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: "--space".to_owned(),
        expected: form.to_owned(),
        valid: None,
    });
    assert_eq!(options, [argument.clone(), argument.clone(), argument]);
    assert_eq!(
        variable,
        ProgramRefusal::InvalidVariable(InvalidVariable {
            variable: "KINEGRAPH_SPACE".to_owned(),
            expected: form.to_owned(),
        })
    );
}

/// A credential that is none is refused as `credential_unusable` by command line §5's word for why, with where the leaf was to ask.
///
/// Scenario: a leaf in the space `shop` is told a credential with a space inside by its variable, one that is not UTF-8, and a file that is not there.
///
/// Expected behavior:
/// - the first is `white_space` of the variable, the second and the third `unreadable`, of the variable and of the file;
/// - each refusal's place names the development server and the space.
#[test]
fn a_credential_that_is_none_is_refused_by_its_word_with_where_the_leaf_asks() {
    let mut not_utf8 = told(&[]);
    not_utf8.insert(
        "KINEGRAPH_CREDENTIAL".into(),
        OsString::from_vec(vec![0xff]),
    );
    let mut options = Options::default();
    options.take("space", "shop").unwrap().unwrap();

    let refused = [
        untold(
            options.clone(),
            &told(&[("KINEGRAPH_CREDENTIAL", "s3 cr3t")]),
        ),
        untold(options.clone(), &not_utf8),
        untold(
            options,
            &told(&[("KINEGRAPH_CREDENTIAL_FILE", "/no/such/credential")]),
        ),
    ];

    let unusable =
        |source, why| ProgramRefusal::CredentialUnusable(CredentialUnusable { source, why });
    assert_eq!(
        refused.clone().map(|untold| untold.refusal),
        [
            unusable(CredentialSource::Variable, CredentialWhy::WhiteSpace),
            unusable(CredentialSource::Variable, CredentialWhy::Unreadable),
            unusable(CredentialSource::File, CredentialWhy::Unreadable),
        ]
    );
    for Untold { place, .. } in refused {
        assert_eq!(
            place.server.map(|server| server.value),
            Some(DEVELOPMENT.to_owned())
        );
        assert_eq!(
            place.space.map(|space| space.value.as_str().to_owned()),
            Some("shop".to_owned())
        );
    }
}

/// A next action asks the same server again, about the same space.
///
/// Scenario: a leaf is told `--server http://localhost:8080/` and the space `shop-2_a`.
///
/// Expected behavior:
/// - its next actions end with `--server http://localhost:8080 --space shop-2_a`.
#[test]
fn a_next_action_asks_the_same_server_about_the_same_space() {
    let asking = client("http://localhost:8080/", "shop-2_a", &told(&[])).asking();

    assert_eq!(asking, " --server http://localhost:8080 --space shop-2_a");
}

/// Every word that the line publishes for why a credential is none is given by some cause that the exchange finds.
///
/// Scenario: a leaf in the space `shop` is told, for each cause of `exchange::Unusable`, a credential that has it: an empty one, one that is not UTF-8, one of 8,193 bytes, one with a space inside, one with a control character, and a file that is not there.
///
/// Expected behavior:
/// - the words of the refusals are, together, every word of `CredentialWhy::ALL`.
#[test]
fn each_word_of_why_a_credential_is_none_is_given_by_a_cause() {
    let mut not_utf8 = told(&[]);
    not_utf8.insert(
        "KINEGRAPH_CREDENTIAL".into(),
        OsString::from_vec(vec![0xff]),
    );
    let long = "s".repeat(8193);
    let causes = [
        told(&[("KINEGRAPH_CREDENTIAL", " ")]),
        not_utf8,
        told(&[("KINEGRAPH_CREDENTIAL", &long)]),
        told(&[("KINEGRAPH_CREDENTIAL", "s3 cr3t")]),
        told(&[("KINEGRAPH_CREDENTIAL", "s3cr3t\u{7f}")]),
        told(&[("KINEGRAPH_CREDENTIAL_FILE", "/no/such/credential")]),
    ];
    let mut options = Options::default();
    options.take("space", "shop").unwrap().unwrap();

    let words: BTreeSet<&str> = (causes.iter())
        .filter_map(|variables| {
            let refusal = untold(options.clone(), variables).refusal;
            if let ProgramRefusal::CredentialUnusable(CredentialUnusable { why, .. }) = refusal {
                Some(why.name())
            } else {
                None
            }
        })
        .collect();

    assert_eq!(words, CredentialWhy::ALL.map(CredentialWhy::name).into());
}
