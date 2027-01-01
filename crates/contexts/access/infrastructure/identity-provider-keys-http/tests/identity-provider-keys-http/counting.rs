// SPDX-License-Identifier: Apache-2.0
//! Which keys of an identity provider's document count, and that each of one `kid` is tried (principals §2.1).

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kinegraph_principals::{Proof, Signed};
use serde_json::{Value, json};

use crate::arranged::{Arranged, Moved, gives, proved, signed};
use crate::giving::Giving;
use crate::signing::Signing;
use crate::suite::example;

/// Returns what an adapter says of `signed` where its identity provider gives `keys`.
fn said(keys: &[Value], signed: &Signed) -> Proof {
    let reply = gives(keys);
    let giving = Giving::replying(move |_| reply.clone());
    Arranged::of(&[("ci", giving.address(), "/")], Moved::new()).at(0, signed)
}

/// Returns `key` with `value` at `name`, or without `name` where it is null.
fn with(key: &Value, name: &str, value: Value) -> Value {
    let mut changed = key.clone();
    let members = changed.as_object_mut().unwrap();
    members.remove(name);
    if !value.is_null() {
        members.insert(name.to_owned(), value);
    }
    changed
}

/// A key counts where it names a `kid`, is for signing or says nothing of its use, and is of a kind that a server takes; any other is as if it were not there, and spoils none beside it.
///
/// Scenario: an identity provider gives a key that signed what is asked: as it is, and with no `use`; then with the use `enc`, with a `use` that is no text, with no `kid`, with a number for it, of the curve P-384, of an unknown kind, with an `x` and with a `y` of 31 bytes, and with an `x` that is no base64url; then as it is, beside each of those, a text and a number.
///
/// Expected behavior:
/// - the first two prove what was signed;
/// - each of the next is no such key;
/// - the last proves it.
#[test]
fn a_key_counts_by_its_kid_its_use_and_its_kind() {
    let key = Signing::new();
    let (public, signed) = (key.public("first"), signed(&key, "first"));
    let short = URL_SAFE_NO_PAD.encode([1; 31]);
    let none = [
        with(&public, "use", json!("enc")),
        with(&public, "use", json!(["sig"])),
        with(&public, "kid", Value::Null),
        with(&public, "kid", json!(1)),
        with(&public, "crv", json!("P-384")),
        with(&public, "kty", json!("OKP")),
        with(&public, "x", json!(short)),
        with(&public, "y", json!(short)),
        with(&public, "x", json!("no base64url")),
    ];

    for counting in [&public, &with(&public, "use", Value::Null)] {
        assert_eq!(said(std::slice::from_ref(counting), &signed), proved(0));
    }
    for other in &none {
        assert_eq!(
            said(std::slice::from_ref(other), &signed),
            Proof::NoSuchKey,
            "{other}"
        );
    }
    let mut all = none.to_vec();
    all.extend([json!("a text"), json!(7), public]);
    assert_eq!(said(&all, &signed), proved(0));
}

/// An RSA key counts from 2048 bits to 8192, both among them, whatever zeros are written before its modulus and its exponent.
///
/// Scenario: an identity provider gives an RSA key whose modulus, made for the test, has 2047, 2048, 8192 and 8193 bits, and something signed by none of them is asked of each; then RFC 7515's own, with two zero bytes before its modulus, and with one before its exponent, and what it signed.
///
/// Expected behavior:
/// - the keys of 2047 and 8193 bits are no such key, and those of 2048 and 8192 do not prove what they did not sign;
/// - each of the last two proves it.
#[test]
fn an_rsa_key_counts_from_2048_bits_to_8192() {
    let (public, signed) = example("rsa");
    let of_bits = |first: u8, bytes: usize| {
        let mut modulus = vec![1; bytes];
        modulus[0] = first;
        with(&public, "n", json!(URL_SAFE_NO_PAD.encode(modulus)))
    };

    for (first, bytes, expected) in [
        (0x7f, 256, Proof::NoSuchKey),
        (0x80, 256, Proof::NotProved),
        (0xff, 1_024, Proof::NotProved),
        (0x01, 1_025, Proof::NoSuchKey),
    ] {
        assert_eq!(
            said(&[of_bits(first, bytes)], &signed),
            expected,
            "{first:x} and {bytes} bytes"
        );
    }

    let modulus = public["n"].as_str().unwrap();
    let mut zeros = vec![0, 0];
    zeros.extend(URL_SAFE_NO_PAD.decode(modulus).unwrap());
    let exponent = URL_SAFE_NO_PAD.encode([0, 1, 0, 1]);
    for zeros in [
        with(&public, "n", json!(URL_SAFE_NO_PAD.encode(zeros))),
        with(&public, "e", json!(exponent)),
    ] {
        assert_eq!(said(&[zeros], &signed), proved(0));
    }
}

/// Each key of one `kid` is tried, whatever its kind, and where none of them signed, what was signed is not proved.
///
/// Scenario: what an RSA key and what a key on P-256 signed is asked where an identity provider gives the two by the `kid` `same`; then what the second signed, where it gives another on P-256 before it by that `kid`, and where it gives the RSA key alone.
///
/// Expected behavior:
/// - each is proved where its key is given, and the last is not proved.
#[test]
fn each_key_of_one_kid_is_tried() {
    let (rsa, by_rsa) = example("same");
    let (key, other) = (Signing::new(), Signing::new());
    let by_key = signed(&key, "same");
    let both = [rsa.clone(), key.public("same")];
    let two = [other.public("same"), key.public("same")];

    assert_eq!(said(&both, &by_rsa), proved(0));
    assert_eq!(said(&both, &by_key), proved(0));
    assert_eq!(said(&two, &by_key), proved(0));
    assert_eq!(said(&[rsa], &by_key), Proof::NotProved);
}
