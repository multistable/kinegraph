// SPDX-License-Identifier: Apache-2.0
//! The adapter passes the port's suite, with a key of each kind: those of RFC 7515's own examples, and one on P-256 that the test makes.

use std::net::TcpListener;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use identity_provider_keys::{Arranged as Suite, suite};
use kinegraph_principals::{Algorithm, Signed};
use serde_json::{Value, json};

use crate::arranged::{Arranged, Moved, gives, signed};
use crate::giving::Giving;
use crate::signing::Signing;

/// Returns the public key of RFC 7515's appendix A.2, of the `kid` `kid`, and what it signed there for the identity provider `ci`, put together from parts of which none is a key or a credential.
pub(crate) fn example(kid: &str) -> (Value, Signed) {
    let modulus = [
        "ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddxHmfHQp",
        "-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMsD1W_YpRPEwOW",
        "vG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSHSXndS5z5rexMdbBYUs",
        "LA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9k",
        "G4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8NAco9_h9iaGNj8q2ethFkMLs91kzk2",
        "PAcDTW9gb54h4FRWyuXpoQ",
    ]
    .concat();
    let signature = [
        "cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5RZmh7",
        "AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4",
        "BAynRFdiuB--f_nZLgrnbyTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K",
        "0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHWEsqtFZESc6BfI7noOPqv",
        "hJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrB",
        "p0igcN_IoypGlUPQGe77Rw",
    ]
    .concat();
    let public = json!({"kty": "RSA", "kid": kid, "n": modulus, "e": "AQAB"});
    (public, signed_there(kid, Algorithm::Rs256, &signature))
}

/// Returns the public key of RFC 7515's appendix A.3, of the `kid` `kid`, and what it signed there, as [`example`] returns those of A.2.
fn example_on_p_256(kid: &str) -> (Value, Signed) {
    let x = ["f83OJ3D2xF1Bg8vub9tLe1", "gHMzV76e8Tus9uPHvRVEU"].concat();
    let y = ["x_FEzRu9m36HLN_tue659L", "NpXW6pCyStikYjKIWI5a0"].concat();
    let signature = [
        "DtEhU3ljbEg8L38VWAfUAqOyKAM6-Xx-F4GawxaepmX",
        "FCgfTjDxw5djxLa8ISlSApmWQxfKTUJqPP3-Kg6NU1Q",
    ]
    .concat();
    let public = json!({"kty": "EC", "crv": "P-256", "kid": kid, "x": x, "y": y});
    (public, signed_there(kid, Algorithm::Es256, &signature))
}

/// Returns what RFC 7515's examples of appendix A sign, the same claims under a header that names `algorithm`, with `signature`, in base64url, by the `kid` `kid` for the identity provider `ci`.
fn signed_there(kid: &str, algorithm: Algorithm, signature: &str) -> Signed {
    let header = match algorithm {
        Algorithm::Rs256 => r#"{"alg":"RS256"}"#,
        Algorithm::Es256 => r#"{"alg":"ES256"}"#,
    };
    let claims = [
        r#"{"iss":"joe","#,
        r#" "exp":1300819380,"#,
        r#" "http://example.com/is_root":true}"#,
    ]
    .join("\r\n");
    let bytes = [header, &claims].map(|part| URL_SAFE_NO_PAD.encode(part));
    Signed {
        prefix: "ci".parse().unwrap(),
        kid: kid.to_owned(),
        algorithm,
        bytes: bytes.join(".").into_bytes(),
        signature: URL_SAFE_NO_PAD.decode(signature).unwrap(),
    }
}

/// The adapter keeps to the port, with a key of each kind: its proof carries the instant at which it found it, after the keys were read and not that of their reading, and one identity provider's key proves nothing of another's.
///
/// Scenario: a server gives the keys of RFC 7515's examples, the one on P-256 of appendix A.3 and the RSA key of A.2, moving the clock by 10 seconds before it gives them; a second gives two keys of another identity provider, one on P-256 that the test made and the RSA key again, each by a `kid` of its own; and a third one's keys are at a port where no one listens. The port's suite is run over an adapter that read nothing, once with what the RFC signed by the first one's key on P-256 and by the other's RSA key, and once with what each signed by its key of the other kind, and moves the clock on to 40 seconds while the keys are held.
///
/// Expected behavior:
/// - each run passes, and each of the two servers was asked once in each, since none was a minute long.
#[test]
fn the_adapter_passes_the_port_s_suite_with_a_key_of_each_kind() {
    let free = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    };
    let another = Signing::new();
    let (p_256, by_p_256) = example_on_p_256("p-256");
    let (rsa, by_rsa) = example("rsa");
    let (another_rsa, by_another_rsa) = example("another-rsa");
    let by_another = signed(&another, "another-p-256");

    for (signed, other) in [(by_p_256, by_another_rsa), (by_rsa, by_another)] {
        let clock = Moved::new();
        let (moving, keys) = (clock.clone(), [p_256.clone(), rsa.clone()]);
        let giving = Giving::replying(move |_| {
            moving.to(10);
            gives(&keys)
        });
        let others = gives(&[another.public("another-p-256"), another_rsa.clone()]);
        let others = Giving::replying(move |_| others.clone());
        let places = [
            ("ci", giving.address(), "/"),
            ("other", others.address(), "/"),
            ("gone", free, "/"),
        ];
        let arranged = Arranged::of(&places, clock);
        let suite_s = Suite {
            other: Signed {
                prefix: "other".parse().unwrap(),
                ..other
            },
            unreadable: Signed {
                prefix: "gone".parse().unwrap(),
                ..signed.clone()
            },
            read: arranged.clock.now() + Duration::from_secs(10),
            signed,
        };

        let later = || {
            arranged.clock.to(40);
            arranged.clock.now()
        };
        let held = (arranged.runtime).block_on(suite(&arranged.adapter, &suite_s, later));

        assert_eq!(held, Ok(()), "{suite_s:?}");
        assert_eq!(giving.asked().len(), 1);
        assert_eq!(others.asked().len(), 1);
    }
}
