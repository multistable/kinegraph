// SPDX-License-Identifier: Apache-2.0
//! The identity providers (settings §3), and what a start refuses of them (principals §6.2 to §6.5).

use access::Role;
use exchange::Place;
use kinegraph_settings::{Layer, Mode};
use principals::{ClaimValue, Gives, IdentityProvider, Required, RoleGiven, SpaceGiven, Spaces};
use serde_json::Number;

use crate::given::{SQLITE, refused, settings};

/// The page that states the settings, as the repository holds it.
const PAGE: &str = include_str!("../../../../../docs/spec/settings.md");

/// What an identity provider's `role` takes, as a refusal says it.
const ROLE: &str = "one of `viewer`, `operator`, `admin` and `worker`, or a table of `claim`, a claim's name, and `gives`, a list of tables that each hold a `value` and a `role`";

/// What an identity provider's `space` takes, as a refusal says it.
const SPACE: &str = "a space's name, `\"*\"` for every space, or a table of the one key `claim`, the name of the claim that holds the space";

/// Returns an identity provider's table, as the file writes one under its header, with `instead` in place of the lines of its keys `but`: whole, its role is `viewer` and its space `north`.
fn table(but: &[&str], instead: &str) -> String {
    let lines: String = [
        r#"issuer = "https://id.example.com""#,
        r#"keys = "https://id.example.com/keys""#,
        r#"audience = "kinegraph""#,
        r#"prefix = "ci""#,
        r#"space = "north""#,
        r#"role = "viewer""#,
    ]
    .into_iter()
    .filter(|line| !but.iter().any(|key| line.starts_with(&format!("{key} ="))))
    .flat_map(|line| [line, "\n"])
    .collect();
    format!("[[access.identity_providers]]\n{lines}{instead}\n")
}

/// Returns the change that each refusal of a start given the file `file` asks, each of `access.identity_providers` from the file.
fn changes(file: &str) -> Vec<String> {
    let refusals = refused(settings(Some(file), &[], &[]));
    (refusals.into_iter())
        .map(|(setting, layer, change)| {
            assert_eq!(
                (setting.as_str(), layer),
                ("access.identity_providers", Layer::File),
                "{change}"
            );
            change
        })
        .collect()
}

/// An identity provider is read with each of its keys, in each form that the page gives it, and those that may be left out have their defaults; where its keys are stands beside it, by its prefix.
///
/// Scenario: a file names two identity providers: one with the six keys that each has, whose space is every space; and one with a `name`, claims that it requires of each kind of value, a space by a claim, a role by the values of a claim, of each kind too, and its keys on the machine itself.
///
/// Expected behavior:
/// - both are read, in their order, the first named by `sub` and requiring nothing;
/// - each one's keys are at the place that it names.
#[test]
fn identity_providers_are_read_in_each_form_of_their_keys() {
    let first = table(&["space"], "space = \"*\"");
    let second = r#"
[[access.identity_providers]]
issuer = "https://clusters.example.com/id/4f1c"
keys = "http://127.0.0.1:8080/keys?v=2"
audience = "https://kinegraph.example.com"
prefix = "platform"
name = "client"
required = { branch = "main", "a b" = 7, share = 0.5, protected = true }
space = { claim = "team" }
role = { claim = "groups", gives = [{ value = "support", role = "operator" }, { value = 7, role = "admin" }, { value = true, role = "worker" }] }
"#;
    let text = |text: &str| ClaimValue::Text(text.to_owned());
    let seven = || ClaimValue::Number(Number::from(7));
    let half = ClaimValue::Number(Number::from_f64(0.5).unwrap());
    let required = |claim: &str, value| Required {
        claim: claim.to_owned(),
        value,
    };
    let gives = |value, role| Gives { value, role };

    let settings = settings(Some(&format!("{first}{second}")), &[], &[]).unwrap();

    assert_eq!(
        settings.identity_providers().in_order(),
        [
            IdentityProvider {
                issuer: "https://id.example.com".to_owned(),
                audience: "kinegraph".to_owned(),
                prefix: "ci".parse().unwrap(),
                name: "sub".to_owned(),
                required: Vec::new(),
                space: SpaceGiven::Same(Spaces::Every),
                role: RoleGiven::Same(Role::Viewer),
            },
            IdentityProvider {
                issuer: "https://clusters.example.com/id/4f1c".to_owned(),
                audience: "https://kinegraph.example.com".to_owned(),
                prefix: "platform".parse().unwrap(),
                name: "client".to_owned(),
                required: vec![
                    required("branch", text("main")),
                    required("a b", seven()),
                    required("share", half),
                    required("protected", ClaimValue::Boolean(true)),
                ],
                space: SpaceGiven::Claim("team".to_owned()),
                role: RoleGiven::Claim {
                    claim: "groups".to_owned(),
                    gives: vec![
                        gives(text("support"), Role::Operator),
                        gives(seven(), Role::Admin),
                        gives(ClaimValue::Boolean(true), Role::Worker),
                    ],
                },
            },
        ]
    );
    let places = [
        ("ci", "https://id.example.com/keys"),
        ("platform", "http://127.0.0.1:8080/keys?v=2"),
    ]
    .map(|(prefix, place)| (prefix.parse().unwrap(), Place::parse(place).unwrap()));
    assert_eq!(settings.identity_provider_keys(), places);
}

/// The page's own example is read, but for its keys for people, which this server refuses by their names.
///
/// Scenario: the identity provider's table of the page's example file is given to a start in production with no listed credential, without the lines of the keys for people; then as the page writes it, with `scopes` beside them.
///
/// Expected behavior:
/// - the first starts, in production, and trusts the page's `staff`;
/// - the second is refused for `people`, `client_secret_file` and `scopes` alone, in the file's order.
#[test]
fn the_page_s_example_is_read_but_for_its_keys_for_people() {
    let (_, example) = PAGE.split_once("[[access.identity_providers]]\n").unwrap();
    let (example, _) = example.split_once("\n\n").unwrap();
    let whole = format!("[[access.identity_providers]]\n{example}\nscopes = [\"groups\"]\n");
    let for_people = ["people", "client_secret_file", "scopes"];
    let programs: String = (whole.lines())
        .filter(|line| !for_people.iter().any(|key| line.starts_with(key)))
        .flat_map(|line| [line, "\n"])
        .collect();

    let started = settings(Some(&programs), &[("--mode", "production")], &SQLITE).unwrap();

    assert_eq!(started.mode(), Mode::Production);
    let trusted = started.identity_providers().in_order();
    assert_eq!(
        (trusted.iter().map(|one| one.prefix.as_str())).collect::<Vec<_>>(),
        ["staff"]
    );
    assert_eq!(
        changes(&whole),
        for_people.map(|key| format!(
            "Remove `{key}` from identity provider 1: this server reads the keys `issuer`, `keys`, `audience`, `prefix`, `name`, `required`, `space` and `role` of an identity provider alone."
        ))
    );
}

/// Each key that an identity provider must have and has not is refused, and so is an item that is no table, each with its place in the list; written as no list, the setting is refused once.
///
/// Scenario: a file names an identity provider by an empty table, and then the number 3; another writes the setting as a text.
///
/// Expected behavior:
/// - six refusals of the first, in the order of the page's keys, and one of the second;
/// - one of the text, which says to write a list of tables.
#[test]
fn each_key_that_an_identity_provider_lacks_is_refused() {
    let lacking = changes("access.identity_providers = [{}, 3]");
    let text = changes("access.identity_providers = \"ci\"");

    assert_eq!(
        lacking,
        [
            "Give identity provider 1 its `issuer`: a text of one character or more.".to_owned(),
            "Give identity provider 1 its `keys`: an `https://` address, or an `http://` one at `127.0.0.1`, `[::1]` or `localhost`, with no user and no fragment, and with each character that an address does not hold written as `%` and its two hexadecimal digits.".to_owned(),
            "Give identity provider 1 its `audience`: a text of one character or more.".to_owned(),
            "Give identity provider 1 its `prefix`: a lower-case letter, and then lower-case letters, digits and `-`, 32 characters at most.".to_owned(),
            format!("Give identity provider 1 its `space`: {SPACE}."),
            format!("Give identity provider 1 its `role`: {ROLE}."),
            "Write identity provider 2 as a table of `issuer`, `keys`, `audience`, `prefix`, `name`, `required`, `space` and `role`.".to_owned(),
        ]
    );
    assert_eq!(
        text,
        [
            "Write `access.identity_providers` as a list of tables, each under `[[access.identity_providers]]`."
        ]
    );
}

/// A key of an identity provider written as what it does not take is refused, by its name and with what it takes.
///
/// Scenario: for each key, a file names one identity provider, whole but for that key, which it writes: `issuer` and `name` empty and as a number; `audience` empty and as a list; `keys` over no TLS at another machine, as no address and as a number; `prefix` in capitals, empty and as a number, and as `listed` and `dev`; `required` as a list and as a text, and with a list and a number that JSON does not write among its values; `space` as a name that no space has, as a table with no `claim`, with another key and with an empty `claim`; and `role` as `boss`, as a table with no `claim`, with no `gives` and with another key, and with items of `gives` that are no table, that give no role of the four, that have a table for a value and that have another key.
///
/// Expected behavior:
/// - each file is refused, with one refusal for each fault, and none that repeats what was written but the name of a key or of a claim.
#[test]
fn a_key_of_an_identity_provider_that_takes_something_else_is_refused() {
    let text = "a text of one character or more";
    let claim = "a claim's name, of one character or more";
    let place = "an `https://` address, or an `http://` one at `127.0.0.1`, `[::1]` or `localhost`, with no user and no fragment, and with each character that an address does not hold written as `%` and its two hexadecimal digits";
    let prefix =
        "a lower-case letter, and then lower-case letters, digits and `-`, 32 characters at most";
    for (key, values, takes) in [
        ("issuer", &[r#""""#, "1"][..], text),
        ("audience", &[r#""""#, r#"["a"]"#], text),
        ("name", &[r#""""#, "1"], claim),
        (
            "keys",
            &[r#""http://id.example.com/keys""#, r#""keys""#, "1"],
            place,
        ),
        ("prefix", &[r#""CI""#, r#""""#, "1"], prefix),
        (
            "required",
            &[r#"["a"]"#, r#""a""#],
            "a table from a claim's name, of one character or more, to the value that the claim must have",
        ),
        (
            "space",
            &[
                r#""North""#,
                "{}",
                r#"{ claim = "" }"#,
                r#"{ claim = "team", of = 1 }"#,
            ],
            SPACE,
        ),
        (
            "role",
            &[
                r#""boss""#,
                "{ gives = [] }",
                r#"{ claim = "groups" }"#,
                r#"{ claim = "groups", gives = [], of = 1 }"#,
            ],
            ROLE,
        ),
    ] {
        for value in values {
            let file = table(&[key], &format!("{key} = {value}"));

            let expected = format!("Write the `{key}` of identity provider 1 as {takes}.");
            assert_eq!(changes(&file), [expected], "{key} = {value}");
        }
    }

    for taken in ["listed", "dev"] {
        assert_eq!(
            changes(&table(&["prefix"], &format!("prefix = \"{taken}\""))),
            [
                "Give identity provider 1 another `prefix`: `listed` and `dev` begin the names of principals that no identity provider has."
            ]
        );
    }
    let required = table(
        &[],
        r#"required = { branch = ["main"], "a b" = nan, tag = 1 }"#,
    );
    assert_eq!(
        changes(&required),
        ["branch", "\"a b\""].map(|claim| format!(
            "Write the value of `{claim}` in the `required` of identity provider 1 as a text, a number, or `true` or `false`."
        ))
    );
    let gives = table(
        &["role"],
        r#"role = { claim = "groups", gives = [1, { value = "a", role = "boss" }, { value = "b", role = "viewer" }, { value = {}, role = "viewer" }, { value = "c", role = "viewer", of = 1 }] }"#,
    );
    assert_eq!(
        changes(&gives),
        [1, 2, 4, 5].map(|place| format!(
            "Write item {place} of the `gives` of identity provider 1 as a table of `value`, a text, a number, or `true` or `false`, and `role`, one of `viewer`, `operator`, `admin` and `worker`."
        ))
    );
}

/// An identity provider requires no claim whose name is empty, as no other key of it names one.
///
/// Scenario: the `required` of a file's one identity provider holds a claim whose name is the empty text, beside one that is right, and then beside one whose value is a table.
///
/// Expected behavior:
/// - the first is refused once, for the name;
/// - the second is refused for the name and for the other claim's value.
#[test]
fn a_claim_that_an_identity_provider_requires_has_a_name() {
    let unnamed =
        "Give each claim in the `required` of identity provider 1 a name of one character or more.";
    let value = "Write the value of `tag` in the `required` of identity provider 1 as a text, a number, or `true` or `false`.";

    let one = table(&[], r#"required = { branch = "main", "" = "a" }"#);
    let two = table(&[], r#"required = { "" = "a", tag = {} }"#);

    assert_eq!(changes(&one), [unnamed]);
    assert_eq!(changes(&two), [unnamed, value]);
}

/// More than eight identity providers are refused, and two of one issuer or of one prefix, each pair by its places in the file; one that is refused for a key keeps its place, and is compared with none.
///
/// Scenario: a file names eight, each with an issuer and a prefix of its own, and then nine; another names four: the first with no role and the issuer and the prefix of the fourth, the third with the issuer of the second, and the fourth with the prefix of the second.
///
/// Expected behavior:
/// - the eight are read, and the nine are refused once, for their number;
/// - three refusals of the other: the first one's role, the third one's issuer and the fourth one's prefix.
#[test]
fn identity_providers_past_eight_or_of_one_issuer_or_prefix_are_refused() {
    let of = |issuer: &str, prefix: &str| {
        let own = format!("issuer = \"https://{issuer}.example.com\"\nprefix = \"{prefix}\"");
        table(&["issuer", "prefix"], &own)
    };
    let nine: Vec<String> = ('a'..='i')
        .map(|letter| of(&letter.to_string(), &letter.to_string()))
        .collect();
    let no_role = of("d", "b").replace("role = \"viewer\"\n", "");
    let twice = [no_role, of("b", "b"), of("b", "c"), of("d", "b")].concat();

    let eight = settings(Some(&nine[..8].concat()), &[], &[]).unwrap();

    assert_eq!(eight.identity_providers().in_order().len(), 8);
    assert_eq!(
        changes(&nine.concat()),
        ["Name 8 identity providers at most."]
    );
    assert_eq!(
        changes(&twice),
        [
            format!("Give identity provider 1 its `role`: {ROLE}."),
            "Give identity provider 3 an `issuer` of its own: identity provider 2 has that one."
                .to_owned(),
            "Give identity provider 4 a `prefix` of its own: identity provider 2 has that one."
                .to_owned(),
        ]
    );
}
