// SPDX-License-Identifier: Apache-2.0
//! What a proved credential's claims say: its audience, its instants, the claims that the settings require, and the name, the space and the role that it gives its principal (principals §2.1, checks 6 to 10; settings §3).

use std::time::{Duration, UNIX_EPOCH};

use access::{Check, Role};
use kinegraph_principals::{
    ClaimValue, Gives, IdentityProvider, NoPrincipal, Principal, Proof, Required, RoleGiven,
    SpaceGiven, Spaces,
};
use serde_json::{Number, Value, json};

use crate::by_name::space;
use crate::jws::{NOW, now};
use crate::trusted::{
    claims, credential_of, header, judged, proved, provider, refused, with, without,
};

/// Returns the check at which the tests' server refuses a proved credential of the claims that `claims` writes, or none where it is believed.
///
/// # Panics
///
/// Where it is refused, and not for a check.
fn fails(claims: &str) -> Option<Check> {
    fails_of(provider(), claims)
}

/// Returns the check at which a server that trusts `provider` refuses a proved credential of the claims that `claims` writes, or none where it is believed.
///
/// # Panics
///
/// Where it is refused, and not for a check.
fn fails_of(provider: IdentityProvider, claims: &str) -> Option<Check> {
    match proved(provider, claims) {
        Ok(_) => None,
        Err(NoPrincipal::CredentialRefused(check)) => Some(check),
        Err(
            no @ (NoPrincipal::Unauthenticated
            | NoPrincipal::KeysUnavailable
            | NoPrincipal::ForeignOrigin),
        ) => panic!("the credential is refused for no check: {no:?}"),
    }
}

/// `aud` holds the identity provider's audience where it is that text, or a list with that text among its items (RFC 7519 §4.1.3).
///
/// Scenario: credentials are presented whose `aud` is the audience; a list of it alone, and of it after another text and a number; another text, one that begins as it does, an empty list, a list of others, a number and an object; one with none; and one with `aud` twice, each the audience.
///
/// Expected behavior:
/// - the first three are believed, and each other fails `audience`.
#[test]
fn an_audience_is_held_by_a_text_or_by_a_list() {
    let aud = |aud: &str| fails(&with(&claims(), "aud", aud));

    for held in [
        r#""kinegraph""#,
        r#"["kinegraph"]"#,
        r#"["another",1,"kinegraph"]"#,
    ] {
        assert_eq!(aud(held), None, "{held}");
    }
    for other in [
        r#""another""#,
        r#""kinegraph-2""#,
        "[]",
        r#"["another",["kinegraph"]]"#,
        "1",
        r#"{"kinegraph":"kinegraph"}"#,
        r#""kinegraph","aud":"kinegraph""#,
    ] {
        assert_eq!(aud(other), Some(Check::Audience), "{other}");
    }
    assert_eq!(fails(&without(&claims(), "aud")), Some(Check::Audience));
}

/// The server's clock may be 30 seconds past `exp`, and 30 seconds short of `nbf` and of `iat`, and no more, to the fraction of a second, wherever it stands.
///
/// Scenario: at an instant of 2027, and at the one an hour before the first of 1970, credentials are presented whose `exp` is 30 seconds, 30.5 and 31 before it, and 30 seconds before it less half a second; and whose `nbf`, and then whose `iat`, is as far after it.
///
/// Expected behavior:
/// - 29.5 and 30 seconds are believed;
/// - 30.5 and 31 fail `expired`, `early` and `issued`.
#[test]
fn a_clock_may_differ_by_thirty_seconds_and_no_more() {
    let before = UNIX_EPOCH - Duration::from_hours(1);
    for (at, clock) in [(now(), f64::from(NOW)), (before, -3_600.0)] {
        let mut good = claims();
        for claim in ["exp", "nbf", "iat"] {
            good[claim] = json!(clock);
        }
        for (by, believed) in [(29.5, true), (30.0, true), (30.5, false), (31.0, false)] {
            for (claim, instant, check) in [
                ("exp", clock - by, Check::Expired),
                ("nbf", clock + by, Check::Early),
                ("iat", clock + by, Check::Issued),
            ] {
                let claims = with(&good, claim, &json!(instant).to_string());
                let credential = credential_of(&header().to_string(), &claims);

                let judged = judged(provider(), &credential, Proof::Proved { at });

                assert_eq!(
                    judged.err(),
                    (!believed).then_some(NoPrincipal::CredentialRefused(check)),
                    "{claim} by {by} at {clock}"
                );
            }
        }
    }
}

/// An instant is a number of seconds from the first of 1970 to the last of 9999, and from the first of the year 0: a claim of one that is anything else, or that is there twice, fails the check that reads it, and none ends the program. `exp` and `iat` must be there, and `nbf` need not.
///
/// Scenario: credentials are presented with each of `exp`, `nbf` and `iat` as a text of a number, `null`, a list, a number past the year 9999, one before the year 0, one past every double, and twice; then with each missing; then with an `exp` in the last second of 9999 and an `iat` in the first of the year 0.
///
/// Expected behavior:
/// - each of the first fails `expired`, `early` and `issued`;
/// - with no `exp` it fails `expired`, with no `iat` `issued`, and with no `nbf` it is believed;
/// - the last is believed.
#[test]
fn an_instant_that_is_no_instant_fails_the_check_that_reads_it() {
    for (claim, check) in [
        ("exp", Check::Expired),
        ("nbf", Check::Early),
        ("iat", Check::Issued),
    ] {
        let twice = format!("{NOW},\"{claim}\":{NOW}");
        for value in [
            r#""1800000000""#,
            "null",
            "[1800000000]",
            "253402300800",
            "1e300",
            "-62167219201",
            "1e999",
            twice.as_str(),
        ] {
            assert_eq!(
                fails(&with(&claims(), claim, value)),
                Some(check),
                "{claim} {value}"
            );
        }
    }

    assert_eq!(fails(&without(&claims(), "exp")), Some(Check::Expired));
    assert_eq!(fails(&without(&claims(), "iat")), Some(Check::Issued));
    assert_eq!(fails(&without(&claims(), "nbf")), None);
    let widest = with(&claims(), "exp", "253402300799");
    let widest: Value = serde_json::from_str(&widest).unwrap();
    assert_eq!(fails(&with(&widest, "iat", "-62167219200")), None);
}

/// Each required claim must be there with exactly the value that the settings give, of its type: a number is the same however it is written, and a whole one is compared exactly.
///
/// Scenario: an identity provider requires a text, then `7`, then 2^53 + 1, then `0.5`, then `true`, then `false`, of the claim `said`; to each, credentials are presented with that value, in each form that it has, and with others, a list of the value among them; then one with no such claim, and one with it twice. To an identity provider that requires a repository and then a branch, credentials are presented with both, with another branch, with no branch, and with another repository.
///
/// Expected behavior:
/// - the value is believed in each of its forms, and each other credential fails `claims`;
/// - of the two that are required, both are believed, and each other credential fails `claims`.
#[test]
fn a_required_claim_has_exactly_the_value_that_is_required() {
    let said = |value: ClaimValue, claim: &str| {
        let provider = IdentityProvider {
            required: vec![Required {
                claim: "said".to_owned(),
                value,
            }],
            ..provider()
        };
        fails_of(provider, &with(&claims(), "said", claim))
    };
    let text = |text: &str| ClaimValue::Text(text.to_owned());
    let number = |number: u64| ClaimValue::Number(Number::from(number));
    let half = ClaimValue::Number(Number::from_f64(0.5).unwrap());
    let rows: [(ClaimValue, &[&str], &[&str]); 6] = [
        (
            text("main"),
            &[r#""main""#],
            &[r#""Main""#, r#""main ""#, r#"["main"]"#, "null"],
        ),
        (number(7), &["7", "7.0", "0.7e1"], &["7.5", r#""7""#, "[7]"]),
        (
            number(9_007_199_254_740_993),
            &["9007199254740993"],
            &["9007199254740992", "9007199254740992.0"],
        ),
        (half, &["0.5", "5e-1"], &["0", "1", "0.25"]),
        (ClaimValue::Boolean(true), &["true"], &["false", "1"]),
        (ClaimValue::Boolean(false), &["false"], &["true", "0"]),
    ];

    for (value, same, others) in rows {
        for claim in same {
            assert_eq!(said(value.clone(), claim), None, "{value:?} {claim}");
        }
        for claim in others {
            assert_eq!(
                said(value.clone(), claim),
                Some(Check::Claims),
                "{value:?} {claim}"
            );
        }
    }
    assert_eq!(
        fails(&without(&claims(), "repository")),
        Some(Check::Claims)
    );
    let twice = r#""shop/orders","repository":"shop/orders""#;
    assert_eq!(
        fails(&with(&claims(), "repository", twice)),
        Some(Check::Claims)
    );

    let required = |claim: &str, value: &str| Required {
        claim: claim.to_owned(),
        value: text(value),
    };
    let two = IdentityProvider {
        required: vec![
            required("repository", "shop/orders"),
            required("branch", "main"),
        ],
        ..provider()
    };
    let mut both = claims();
    both["branch"] = json!("main");
    for (claims, check) in [
        (both.to_string(), None),
        (with(&both, "branch", r#""other""#), Some(Check::Claims)),
        (without(&both, "branch"), Some(Check::Claims)),
        (with(&both, "repository", r#""other""#), Some(Check::Claims)),
    ] {
        assert_eq!(fails_of(two.clone(), &claims), check, "{claims}");
    }
}

/// The principal is named by the text of the claim that the settings name, `sub` where they name none; a claim that is missing, is no text, is empty or holds U+0000 fails `claims`.
///
/// Scenario: a credential is presented to an identity provider that names `sub`, and to one that names `client`, with both claims; then with a `sub` that is empty, that holds U+0000, that is a number, that is missing and that is there twice; then with a claim that nothing reads there twice.
///
/// Expected behavior:
/// - the first is `ci:deploy` and the second `ci:robot 7`;
/// - each of the next five fails `claims`, and the last is believed.
#[test]
fn a_principal_is_named_by_the_claim_that_the_settings_name() {
    let named = with(&claims(), "client", r#""robot 7""#);
    let by_client = IdentityProvider {
        name: "client".to_owned(),
        ..provider()
    };
    let name = |provider| proved(provider, &named).map(|principal| principal.name().to_owned());

    assert_eq!(name(provider()), Ok("ci:deploy".to_owned()));
    assert_eq!(name(by_client), Ok("ci:robot 7".to_owned()));
    for sub in [r#""""#, r#""a\u0000b""#, "7", r#""deploy","sub":"deploy""#] {
        assert_eq!(
            fails(&with(&claims(), "sub", sub)),
            Some(Check::Claims),
            "{sub}"
        );
    }
    assert_eq!(fails(&without(&claims(), "sub")), Some(Check::Claims));
    assert_eq!(fails(&with(&claims(), "client", r#"1,"client":2"#)), None);
}

/// A credential's space is the one that the settings name, or every space, or the one that a claim of it holds, which must be a space's name.
///
/// Scenario: an identity provider gives the space `south`, every space, and the one of the claim `space`; a credential that says `north` is presented to each; then, to the third, one that says `North`, `*`, a list of `north`, nothing, and `north` twice.
///
/// Expected behavior:
/// - the first is in `south`, the second in every space, and the third in `north`;
/// - each of the others fails `space`.
#[test]
fn a_credential_s_space_is_the_settings_or_a_claim_s() {
    let given = |given| {
        let provider = IdentityProvider {
            space: given,
            ..provider()
        };
        proved(provider, &claims().to_string())
    };
    let one = |name| Spaces::One(space(name).unwrap());
    let prefix = "ci".parse().unwrap();
    let operator = |spaces| Ok(Principal::signed(&prefix, "deploy", Role::Operator, spaces));

    for spaces in [one("south"), Spaces::Every] {
        assert_eq!(given(SpaceGiven::Same(spaces.clone())), operator(spaces));
    }
    assert_eq!(
        given(SpaceGiven::Claim("space".to_owned())),
        operator(one("north"))
    );
    for other in [
        r#""North""#,
        r#""*""#,
        r#"["north"]"#,
        "null",
        r#""north","space":"north""#,
    ] {
        assert_eq!(
            fails(&with(&claims(), "space", other)),
            Some(Check::Space),
            "{other}"
        );
    }
    assert_eq!(fails(&without(&claims(), "space")), Some(Check::Space));
}

/// A credential's role is the one that the settings name, or the one that they give for a value of a claim: for a claim that is a list, a value among its items, and of several, the first in the settings' order, whatever the claim's own.
///
/// Scenario: an identity provider gives the role `viewer`; then, by the claim `groups`, `admin` for the text `releases`, `operator` for `support`, `worker` for the number 7 and `viewer` for `true`; credentials are presented with each value alone and in a list, with `support` before `releases`, with values that give nothing beside one that does, and with values that give nothing, an empty list, no such claim, and the claim twice.
///
/// Expected behavior:
/// - each value gives its role, alone and in a list, and `support` before `releases` gives `admin`;
/// - each of the last fails `role`.
#[test]
fn a_credential_s_role_is_the_first_that_the_settings_give_for_its_claim() {
    let text = |text: &str| ClaimValue::Text(text.to_owned());
    let values = [
        (text("releases"), Role::Admin),
        (text("support"), Role::Operator),
        (ClaimValue::Number(Number::from(7)), Role::Worker),
        (ClaimValue::Boolean(true), Role::Viewer),
    ]
    .map(|(value, role)| Gives { value, role });
    let role = |given: RoleGiven, groups: &str| {
        let provider = IdentityProvider {
            role: given,
            ..provider()
        };
        proved(provider, &with(&claims(), "groups", groups))
    };
    let by_claim = RoleGiven::Claim {
        claim: "groups".to_owned(),
        gives: values.to_vec(),
    };
    let prefix = "ci".parse().unwrap();
    let north = Spaces::One(space("north").unwrap());
    let given = |role| Ok(Principal::signed(&prefix, "deploy", role, north.clone()));

    assert_eq!(
        role(RoleGiven::Same(Role::Viewer), r#""releases""#),
        given(Role::Viewer)
    );
    for (groups, expected) in [
        (r#""releases""#, Role::Admin),
        (r#"["releases"]"#, Role::Admin),
        (r#""support""#, Role::Operator),
        (r#"["support"]"#, Role::Operator),
        ("7.0", Role::Worker),
        ("[7]", Role::Worker),
        ("true", Role::Viewer),
        ("[true]", Role::Viewer),
        (r#"["support","releases"]"#, Role::Admin),
        (r#"["visitors",null,{"a":1},"support"]"#, Role::Operator),
    ] {
        assert_eq!(role(by_claim.clone(), groups), given(expected), "{groups}");
    }
    for groups in [
        r#""visitors""#,
        "[]",
        r#"{"releases":"releases"}"#,
        r#"[["releases"]]"#,
        "false",
        r#""releases","groups":"releases""#,
    ] {
        assert_eq!(
            role(by_claim.clone(), groups),
            refused(Check::Role),
            "{groups}"
        );
    }
    assert_eq!(fails(&without(&claims(), "groups")), Some(Check::Role));
}
