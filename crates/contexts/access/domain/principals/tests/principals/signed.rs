// SPDX-License-Identifier: Apache-2.0
//! A signed credential, checked in the page's order to its first failure: the ten checks, what of its header is read, and the credential that a platform gives its programs (principals §2.1).

use access::{Check, Role};
use kinegraph_principals::{
    Algorithm, Authorization, ClaimValue, Gate, Gives, IdentityProvider, IdentityProviders, Listed,
    Mode, NoPrincipal, Presented, Principal, Proof, Required, RoleGiven, Signed, SpaceGiven,
    Spaces,
};
use serde_json::{Value, json};

use crate::by_name::space;
use crate::jws::{NOW, now};
use crate::trusted::{claims, credential_of, header, judged, provider, refused, with};

/// A way in which a credential fails one check of the page's table; the checks are in its order, the three of its seventh row among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// 1: its signature is no base64url.
    Form,
    /// 2: its header names `HS256`.
    Algorithm,
    /// 3: its `iss` is another's.
    Issuer,
    /// 4: the identity provider's keys hold none of its `kid`.
    Key,
    /// 5: the key does not prove it.
    Signature,
    /// 6: its `aud` is another's.
    Audience,
    /// 7: its `exp` is 31 seconds ago.
    Expired,
    /// 7: its `nbf` is in 31 seconds.
    Early,
    /// 7: its `iat` is in 31 seconds.
    Issued,
    /// 8: a required claim has another value.
    Claims,
    /// 9: the claim of its space is no space's name.
    Space,
    /// 10: no value of the claim of its role gives one.
    Role,
}

impl Fault {
    /// Every fault, in the page's order.
    const ALL: [Self; 12] = [
        Self::Form,
        Self::Algorithm,
        Self::Issuer,
        Self::Key,
        Self::Signature,
        Self::Audience,
        Self::Expired,
        Self::Early,
        Self::Issued,
        Self::Claims,
        Self::Space,
        Self::Role,
    ];

    /// Returns the check that a credential with this fault alone fails.
    const fn check(self) -> Check {
        match self {
            Self::Form => Check::Form,
            Self::Algorithm => Check::Algorithm,
            Self::Issuer => Check::Issuer,
            Self::Key => Check::Key,
            Self::Signature => Check::Signature,
            Self::Audience => Check::Audience,
            Self::Expired => Check::Expired,
            Self::Early => Check::Early,
            Self::Issued => Check::Issued,
            Self::Claims => Check::Claims,
            Self::Space => Check::Space,
            Self::Role => Check::Role,
        }
    }
}

/// Returns what the tests' server makes of a credential with each of `faults`, and no other.
fn with_faults(faults: &[Fault]) -> Result<Principal, NoPrincipal> {
    let (mut header, mut claims) = (header(), claims());
    let mut proof = Proof::Proved { at: now() };
    let mut end = "";
    for fault in faults {
        match fault {
            Fault::Form => end = "!",
            Fault::Algorithm => header["alg"] = json!("HS256"),
            Fault::Issuer => claims["iss"] = json!("https://elsewhere.example.com"),
            Fault::Key => proof = Proof::NoSuchKey,
            Fault::Signature => {
                if proof != Proof::NoSuchKey {
                    proof = Proof::NotProved;
                }
            }
            Fault::Audience => claims["aud"] = json!("another"),
            Fault::Expired => claims["exp"] = json!(NOW - 31),
            Fault::Early => claims["nbf"] = json!(NOW + 31),
            Fault::Issued => claims["iat"] = json!(NOW + 31),
            Fault::Claims => claims["repository"] = json!("shop/other"),
            Fault::Space => claims["space"] = json!("No Space"),
            Fault::Role => claims["groups"] = json!(["visitors"]),
        }
    }
    let credential = credential_of(&header.to_string(), &claims.to_string());
    judged(provider(), &format!("{credential}{end}"), proof)
}

/// A signed credential is refused at the first check that it fails, in the page's order, whatever it fails after it.
///
/// Scenario: a credential with no fault is presented; then, for each fault of the twelve, one a check, a credential with that fault alone, and one with it and every later one.
///
/// Expected behavior:
/// - the first is the principal `ci:deploy`, an operator in `north`;
/// - each other is refused at the check of its earliest fault, with every later fault as with none.
#[test]
fn a_signed_credential_is_refused_at_the_first_check_that_it_fails() {
    let north = Spaces::One(space("north").unwrap());
    let prefix = "ci".parse().unwrap();
    assert_eq!(
        with_faults(&[]),
        Ok(Principal::signed(&prefix, "deploy", Role::Operator, north))
    );
    assert_eq!(with_faults(&[]).unwrap().name(), "ci:deploy");

    for (at, fault) in Fault::ALL.into_iter().enumerate() {
        assert_eq!(with_faults(&[fault]), refused(fault.check()), "{fault:?}");
        assert_eq!(
            with_faults(&Fault::ALL[at..]),
            refused(fault.check()),
            "{fault:?} and every later one"
        );
    }
}

/// Where the identity provider's keys cannot be read, a credential that passes the checks that need no key is `keys_unavailable`, whatever its claims say; one that fails one of those is refused at it.
///
/// Scenario: the keys of the identity provider cannot be read, and its credential is presented with no fault, with an `aud` that is another's, and with the algorithm `HS256`.
///
/// Expected behavior:
/// - the first two are `keys_unavailable`, and the third fails `algorithm`.
#[test]
fn a_credential_whose_keys_cannot_be_read_says_so_and_nothing_of_its_claims() {
    let mut elsewhere = claims();
    elsewhere["aud"] = json!("another");
    let mut other = header();
    other["alg"] = json!("HS256");

    let judged = |header: &Value, claims: &Value| {
        let credential = credential_of(&header.to_string(), &claims.to_string());
        judged(provider(), &credential, Proof::Unread)
    };

    assert_eq!(
        judged(&header(), &claims()),
        Err(NoPrincipal::KeysUnavailable)
    );
    assert_eq!(
        judged(&header(), &elsewhere),
        Err(NoPrincipal::KeysUnavailable)
    );
    assert_eq!(judged(&other, &claims()), refused(Check::Algorithm));
}

/// What a credential writes is judged by the check that reads it: a part that is no base64url, a header that is no object, that names a parameter twice or that asks by `crit` for one to be understood fails `form`, whatever its `alg`; an `alg` that is none of the two, in those letters, `algorithm`; claims with no one `iss` of an identity provider's, `issuer`; and a `kid` that is missing or no text, `key`.
///
/// Scenario: credentials are presented whose keys prove whatever is asked of them: of one part, of two and of four; with a header that is no JSON, a list, or with `alg`, `kid` or a parameter that nothing reads there twice, or with `crit`, beside `ES256` and beside `HS256`; with `HS256` and claims that are no base64url; with no `alg`, `none`, `HS256`, `RS512`, `rs256` or a list for it; with claims that are a number, no JSON, without `iss`, with it twice or as a list; and with no `kid`, or a number for it, and with no `kid` and claims without `iss`.
///
/// Expected behavior:
/// - each is refused at the check that the sentence above gives.
#[test]
fn what_a_credential_writes_is_refused_at_the_check_that_reads_it() {
    let good = claims().to_string();
    let whole = credential_of(&header().to_string(), &good);
    let (two, signature) = whole.rsplit_once('.').unwrap();
    let by_header = |header: &str| credential_of(header, &good);
    let by_claims = |claims: &str| credential_of(&header().to_string(), claims);
    let rows = [
        ("short".to_owned(), Check::Form),
        (two.to_owned(), Check::Form),
        (format!("{whole}.{signature}"), Check::Form),
        (format!("{whole}="), Check::Form),
        (by_header("no JSON"), Check::Form),
        (by_header("[]"), Check::Form),
        (
            by_header(r#"{"alg":"none","alg":"ES256","kid":"a"}"#),
            Check::Form,
        ),
        (
            by_header(r#"{"alg":"ES256","kid":"a","kid":"b"}"#),
            Check::Form,
        ),
        (
            by_header(r#"{"alg":"ES256","kid":"a","typ":"a","typ":"a"}"#),
            Check::Form,
        ),
        (
            by_header(r#"{"alg":"ES256","kid":"a","crit":["exp"],"exp":1}"#),
            Check::Form,
        ),
        (
            by_header(r#"{"alg":"HS256","kid":"a","crit":["exp"],"exp":1}"#),
            Check::Form,
        ),
        (
            by_header(r#"{"alg":"HS256","kid":"a"}"#).replacen('.', ".!", 1),
            Check::Form,
        ),
        (by_header(r#"{"kid":"a"}"#), Check::Algorithm),
        (by_header(r#"{"alg":"none","kid":"a"}"#), Check::Algorithm),
        (by_header(r#"{"alg":"HS256","kid":"a"}"#), Check::Algorithm),
        (by_header(r#"{"alg":"RS512","kid":"a"}"#), Check::Algorithm),
        (by_header(r#"{"alg":"rs256","kid":"a"}"#), Check::Algorithm),
        (
            by_header(r#"{"alg":["ES256"],"kid":"a"}"#),
            Check::Algorithm,
        ),
        (by_claims("1"), Check::Issuer),
        (by_claims("no JSON"), Check::Issuer),
        (by_claims("{}"), Check::Issuer),
        (
            by_claims(r#"{"iss":"https://ci.example.com","iss":"https://ci.example.com"}"#),
            Check::Issuer,
        ),
        (
            by_claims(r#"{"iss":["https://ci.example.com"]}"#),
            Check::Issuer,
        ),
        (by_header(r#"{"alg":"ES256"}"#), Check::Key),
        (by_header(r#"{"alg":"ES256","kid":1}"#), Check::Key),
        (credential_of(r#"{"alg":"ES256"}"#, "{}"), Check::Issuer),
    ];

    for (credential, check) in rows {
        let proof = Proof::Proved { at: now() };
        assert_eq!(
            judged(provider(), &credential, proof),
            refused(check),
            "{credential}"
        );
    }
}

/// What no check reads of a credential fails none, also where its value is one that cannot be read.
///
/// Scenario: a credential is presented whose header holds a parameter, and whose claims hold a claim, that nothing reads and that is a number past every double, its signature proved.
///
/// Expected behavior:
/// - it is believed, as `ci:deploy`.
#[test]
fn what_no_check_reads_fails_none() {
    let header = r#"{"alg":"ES256","kid":"first","typ":1e999}"#;
    let credential = credential_of(header, &with(&claims(), "weight", "1e999"));

    let judged = judged(provider(), &credential, Proof::Proved { at: now() });

    assert_eq!(
        judged.map(|principal| principal.name().to_owned()),
        Ok("ci:deploy".to_owned())
    );
}

/// What is to be proved of a credential is its identity provider, its `kid`, its algorithm, the bytes of its first two parts as they are written, and its signature; where its header says that its key is, or what it is, is read by nothing. What the program writes of it says nothing that it holds.
///
/// Scenario: a credential whose header holds `jku`, `jwk` and `x5u` beside `RS256` and its `kid` is presented, and what is to be proved of it is asked; then what is to be proved and the credential are written as a fault would write them.
///
/// Expected behavior:
/// - it is asked of the identity provider `ci`, by the `kid` and the algorithm, over the text before the last dot, with the signature's bytes, and nothing beside;
/// - neither writing holds the `kid`, the bytes or the signature.
#[test]
fn what_is_to_be_proved_says_nothing_of_where_the_header_puts_the_key() {
    let header = json!({
        "alg": "RS256",
        "kid": "first",
        "jku": "https://elsewhere.example.com/keys",
        "x5u": "https://elsewhere.example.com/certificate",
        "jwk": {"kty": "RSA", "kid": "first"},
    });
    let credential = credential_of(&header.to_string(), &claims().to_string());
    let (bytes, _) = credential.rsplit_once('.').unwrap();
    let gate = Gate {
        listed: Listed::default(),
        identity_providers: IdentityProviders::new([provider()]).unwrap(),
        mode: Mode::Production,
    };
    let bearer = format!("Bearer {credential}");

    let Ok(Presented::Unproved(unproved)) =
        gate.principal(Authorization::One(bearer.as_bytes()), None)
    else {
        panic!("the credential is to be proved");
    };

    let asked = Signed {
        prefix: "ci".parse().unwrap(),
        kid: "first".to_owned(),
        algorithm: Algorithm::Rs256,
        bytes: bytes.as_bytes().to_vec(),
        signature: b"signature".to_vec(),
    };
    assert_eq!(unproved.signed(), &asked);
    let written = format!("{asked:?}");
    assert_eq!(
        format!("{unproved:?}"),
        format!("Unproved {{ signed: {written}, .. }}")
    );
    assert_eq!(
        written,
        r#"Signed { prefix: Prefix("ci"), algorithm: Rs256, .. }"#
    );
}

/// The credential that a platform gives each of its programs is believed as it is written: an issuer with a path, a list for `aud`, a `sub` of several parts, a claim that is an object and that nothing reads, and `RS256`, with a role by `sub`.
///
/// Scenario: a server trusts a platform whose issuer is `https://clusters.example.com/id/4f1c`, gives the service `deployer` of `shop` the role `admin` and `runner` the role `worker`, each by its `sub`, in the space `shop`; a credential of each, and of a third service, is presented, its signature proved.
///
/// Expected behavior:
/// - the first is `platform:system:serviceaccount:shop:deployer`, an admin in `shop`, and the second a worker there;
/// - the third fails `role`.
#[test]
fn the_credential_of_a_platform_s_program_is_believed_as_it_is_written() {
    let shop = Spaces::One(space("shop").unwrap());
    let account = |name: &str| format!("system:serviceaccount:shop:{name}");
    let gives = |name: &str, role| Gives {
        value: ClaimValue::Text(account(name)),
        role,
    };
    let platform = IdentityProvider {
        issuer: "https://clusters.example.com/id/4f1c".to_owned(),
        audience: "https://kinegraph.example.com".to_owned(),
        prefix: "platform".parse().unwrap(),
        name: IdentityProvider::NAME.to_owned(),
        required: Vec::<Required>::new(),
        space: SpaceGiven::Same(shop.clone()),
        role: RoleGiven::Claim {
            claim: "sub".to_owned(),
            gives: vec![
                gives("deployer", Role::Admin),
                gives("runner", Role::Worker),
            ],
        },
    };
    let presented = |name: &str| {
        let claims = json!({
            "aud": ["https://kinegraph.example.com"],
            "exp": NOW + 3_607,
            "iat": NOW,
            "iss": "https://clusters.example.com/id/4f1c",
            "jti": "0b9c6f0e-7d0c-4b06-8d52-6f4b6a1f4c11",
            "platform.example.com": {
                "namespace": "shop",
                "serviceaccount": {"name": name, "uid": "6c1d4b9e-1f0a-4f6e-9a53-2b7e8f1c0d22"},
            },
            "nbf": NOW,
            "sub": account(name),
        });
        let header = r#"{"alg":"RS256","kid":"9a1e5c2b"}"#;
        judged(
            platform.clone(),
            &credential_of(header, &claims.to_string()),
            Proof::Proved { at: now() },
        )
    };

    let deployer = presented("deployer").unwrap();
    assert_eq!(
        deployer.name(),
        "platform:system:serviceaccount:shop:deployer"
    );
    assert_eq!(
        deployer,
        Principal::signed(
            &platform.prefix,
            &account("deployer"),
            Role::Admin,
            shop.clone()
        )
    );
    assert_eq!(
        presented("runner"),
        Ok(Principal::signed(
            &platform.prefix,
            &account("runner"),
            Role::Worker,
            shop
        ))
    );
    assert_eq!(presented("visitor"), refused(Check::Role));
}
