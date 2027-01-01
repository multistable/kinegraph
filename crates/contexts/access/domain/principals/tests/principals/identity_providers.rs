// SPDX-License-Identifier: Apache-2.0
//! The identity providers that stand together, and how the prefix of one is written (principals §2.1, §6.4).

use access::Check;
use kinegraph_principals::{
    Authorization, Gate, IdentityProvider, IdentityProviders, Listed, Mode, NoPrefix, NoPrincipal,
    Prefix, Presented, Shared,
};
use serde_json::json;

use crate::trusted::{claims, credential_of, header, provider};

/// Returns the tests' identity provider with the issuer `issuer` and the prefix `prefix`.
fn of(issuer: &str, prefix: &str) -> IdentityProvider {
    IdentityProvider {
        issuer: issuer.to_owned(),
        prefix: prefix.parse().unwrap(),
        ..provider()
    }
}

/// Identity providers are trusted only where no two have one issuer or one prefix, and each that is shared is said with the place of the first that has it: a credential would otherwise be either's, or a name two principals'.
///
/// Scenario: four are named: the third with the issuer of the first, and the fourth with the issuer of the second and the prefix of the first; then the first two alone.
///
/// Expected behavior:
/// - the four are refused for the three, in their order, and the two are trusted, in theirs.
#[test]
fn identity_providers_of_one_issuer_or_one_prefix_do_not_stand_together() {
    let two = [
        of("https://a.example.com", "a"),
        of("https://b.example.com", "b"),
    ];
    let four = [
        two[0].clone(),
        two[1].clone(),
        of("https://a.example.com", "c"),
        of("https://b.example.com", "a"),
    ];

    assert_eq!(
        IdentityProviders::new(four),
        Err(vec![
            Shared::Issuer { first: 0, again: 2 },
            Shared::Issuer { first: 1, again: 3 },
            Shared::Prefix { first: 0, again: 3 },
        ])
    );
    assert_eq!(IdentityProviders::new(two.clone()).unwrap().in_order(), two);
}

/// A credential is the one's whose issuer its `iss` equals, character for character, and no other's: none is that of a server that trusts no identity provider.
///
/// Scenario: of a server that trusts two identity providers, a credential is presented with the `iss` of the second, and then with that text in capitals, with a slash after it, and with its first characters alone; and the first again of a server that trusts none.
///
/// Expected behavior:
/// - the first is to be proved by the second's keys;
/// - each of the others fails `issuer`.
#[test]
fn a_credential_is_the_identity_provider_s_that_its_iss_equals() {
    let two = IdentityProviders::new([
        of("https://a.example.com", "a"),
        of("https://b.example.com", "b"),
    ])
    .unwrap();
    let asked = |identity_providers: &IdentityProviders, iss: &str| {
        let gate = Gate {
            listed: Listed::default(),
            identity_providers: identity_providers.clone(),
            mode: Mode::Production,
        };
        let mut claims = claims();
        claims["iss"] = json!(iss);
        let credential = credential_of(&header().to_string(), &claims.to_string());
        let bearer = format!("Bearer {credential}");
        match gate.principal(Authorization::One(bearer.as_bytes()), None) {
            Ok(Presented::Unproved(unproved)) => Ok(unproved.signed().prefix.clone()),
            Ok(Presented::Known(principal)) => panic!("nothing proves {principal:?}"),
            Err(no) => Err(no),
        }
    };

    assert_eq!(
        asked(&two, "https://b.example.com"),
        Ok("b".parse().unwrap())
    );
    for (identity_providers, iss) in [
        (&two, "HTTPS://B.EXAMPLE.COM"),
        (&two, "https://b.example.com/"),
        (&two, "https://b.example"),
        (&IdentityProviders::default(), "https://b.example.com"),
    ] {
        assert_eq!(
            asked(identity_providers, iss),
            Err(NoPrincipal::CredentialRefused(Check::Issuer)),
            "{iss}"
        );
    }
}

/// A prefix is a lower-case letter, and then lower-case letters, digits and `-`, 32 characters at most, and is neither `listed` nor `dev`, which name principals of no identity provider.
///
/// Scenario: texts are read as prefixes: one letter, one with digits and hyphens, one of 32 characters, and two that begin as the taken ones do; then the empty text, texts that begin with a digit, a hyphen and a capital, that hold an underscore, a colon and a letter of no ASCII, and one of 33 characters; then `listed` and `dev`.
///
/// Expected behavior:
/// - the first five are prefixes; the next are refused for their form, and the last two as taken.
#[test]
fn a_prefix_is_written_as_the_page_says() {
    let longest = "a".repeat(32);
    for text in ["a", "a-2-b", &longest, "listed-2", "devs"] {
        assert_eq!(text.parse::<Prefix>().unwrap().as_str(), text);
    }
    let past = "a".repeat(33);
    for text in ["", "2a", "-a", "Aa", "a_b", "a:b", "é", &past] {
        assert_eq!(text.parse::<Prefix>(), Err(NoPrefix::Form), "{text}");
    }
    for text in ["listed", "dev"] {
        assert_eq!(text.parse::<Prefix>(), Err(NoPrefix::Taken), "{text}");
    }
}
